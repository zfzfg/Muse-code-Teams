//! Windows process spawning for `muse serve` hosts.
//!
//! The official Windows install is `muse.cmd` -> PowerShell launcher ->
//! `muse-bin-*.exe`. We spawn `.cmd`/`.bat` launchers through
//! `%ComSpec%` (`cmd.exe /d /c`) with `CREATE_NO_WINDOW`, apply
//! environment hygiene, and bind every host to a Windows Job Object
//! with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so closing the handle
//! reliably terminates the whole process tree (no orphaned
//! `muse-bin-*.exe`).

use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::{Child, Command};

/// `CREATE_NO_WINDOW` from WinBase.h.
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Arguments for `cmd.exe /d /c <binary> <args...>`, passed as
/// separate process arguments.
///
/// Verified empirically against the real `muse.cmd` (with and without
/// spaces in the path): `CreateProcess`-style quoting by
/// `std::process::Command` already quotes a spaced binary path, and
/// `cmd /c` only strips a wrapping quote pair when the *whole* line
/// is quoted, so separate arguments are the reliable form. (The
/// `@`-prefix workaround from t3code applies to `shell: true`
/// spawning in Node, where the line is built as one string; a single
/// pre-quoted line here fails because the outer quoting backslash-
/// escapes the inner quotes, which `cmd` does not understand.)
pub fn cmd_launcher_args(binary: &Path, args: &[String]) -> Vec<String> {
    let mut out = vec![
        "/d".to_string(),
        "/c".to_string(),
        binary.to_string_lossy().into_owned(),
    ];
    out.extend(args.iter().cloned());
    out
}

fn is_cmd_launcher(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("cmd") | Some("bat")
    )
}

/// Environment additions/removals applied to every spawned host.
#[derive(Debug, Clone, Default)]
pub struct SpawnEnv {
    pub set: HashMap<String, String>,
    /// Keys to remove, matched case-insensitively against the process env.
    pub remove: Vec<String>,
}

impl SpawnEnv {
    /// MCT defaults: `MUSE_NO_AUTO_UPDATE=1`, `TBH_CREDENTIAL_BACKEND=file`
    /// when unset (avoids the Windows keychain failure since Muse 1.4.0),
    /// and drop an inherited `META_API_KEY` so the OAuth login is used.
    pub fn muse_defaults() -> Self {
        let mut set = HashMap::new();
        set.insert("MUSE_NO_AUTO_UPDATE".to_string(), "1".to_string());
        if !has_env_var_ci("TBH_CREDENTIAL_BACKEND") {
            set.insert("TBH_CREDENTIAL_BACKEND".to_string(), "file".to_string());
        }
        Self {
            set,
            remove: vec!["META_API_KEY".to_string()],
        }
    }
}

fn has_env_var_ci(name: &str) -> bool {
    std::env::vars_os().any(|(k, _)| k.to_string_lossy().eq_ignore_ascii_case(name))
}

/// Actual env keys to remove (case-insensitive match against parent env).
fn removal_keys(remove: &[String]) -> Vec<std::ffi::OsString> {
    std::env::vars_os()
        .map(|(k, _)| k)
        .filter(|k| {
            let key = k.to_string_lossy();
            remove.iter().any(|r| key.eq_ignore_ascii_case(r))
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct SpawnConfig {
    pub binary: PathBuf,
    pub args: Vec<String>,
    /// Normal (non-verbatim) path used as `current_dir` for `cmd.exe`.
    pub cwd: PathBuf,
    pub env: SpawnEnv,
}

pub struct SpawnedMuse {
    pub child: Child,
    /// Job handle kept alive for the host lifetime; dropping it kills
    /// the process tree. `None` on non-Windows or when assignment failed.
    pub job: Option<JobHandle>,
    pub stdin: tokio::process::ChildStdin,
    pub stdout: tokio::process::ChildStdout,
    pub stderr: tokio::process::ChildStderr,
    pub pid: Option<u32>,
}

/// Spawn `muse serve ...` with stdio pipes, no console window, joined
/// to a kill-on-close Job Object on Windows.
pub fn spawn_muse(config: &SpawnConfig) -> Result<SpawnedMuse> {
    let mut command = if is_cmd_launcher(&config.binary) {
        let comspec =
            std::env::var_os("ComSpec").unwrap_or_else(|| std::ffi::OsString::from("cmd.exe"));
        let mut c = Command::new(comspec);
        c.args(cmd_launcher_args(&config.binary, &config.args));
        c
    } else {
        let mut c = Command::new(&config.binary);
        c.args(&config.args);
        c
    };

    command
        .current_dir(&config.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for key in removal_keys(&config.env.remove) {
        command.env_remove(&key);
    }
    for (key, value) in &config.env.set {
        command.env(key, value);
    }
    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    command.kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(target_os = "linux")]
    {
        let parent = std::process::id();
        // Only async-signal-safe syscalls between fork and exec. Check the
        // parent again to cover exit before the death signal was installed.
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() as u32 != parent {
                    return Err(std::io::Error::from_raw_os_error(libc::ECHILD));
                }
                Ok(())
            });
        }
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("failed to spawn {}", config.binary.display()))?;

    let pid = child.id();
    #[cfg(windows)]
    let job = pid.and_then(|_| match JobHandle::create_and_assign(&child) {
        Ok(handle) => Some(handle),
        Err(err) => {
            tracing::warn!(error = %err, "failed to assign muse host to job object");
            None
        }
    });
    #[cfg(not(windows))]
    let job: Option<JobHandle> = None;

    let stdin = child.stdin.take().context("child stdin missing")?;
    let stdout = child.stdout.take().context("child stdout missing")?;
    let stderr = child.stderr.take().context("child stderr missing")?;

    Ok(SpawnedMuse {
        child,
        job,
        stdin,
        stdout,
        stderr,
        pid,
    })
}

// ---------------------------------------------------------------------------
// Windows Job Object (raw FFI; avoids a heavy `windows` crate dependency)
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub struct JobHandle {
    handle: std::os::windows::io::RawHandle,
}

#[cfg(windows)]
impl JobHandle {
    pub fn create_and_assign(child: &Child) -> Result<Self> {
        const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
        const JOB_OBJECT_BASIC_LIMIT_INFORMATION: i32 = 2;
        const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;

        #[repr(C)]
        #[derive(Default)]
        struct IoCounters {
            read_operation_count: u64,
            write_operation_count: u64,
            other_operation_count: u64,
            read_transfer_count: u64,
            write_transfer_count: u64,
            other_transfer_count: u64,
        }

        #[repr(C)]
        #[derive(Default)]
        struct BasicLimitInformation {
            per_process_user_time_limit: i64,
            per_job_user_time_limit: i64,
            limit_flags: u32,
            minimum_working_set_size: usize,
            maximum_working_set_size: usize,
            active_process_limit: u32,
            affinity: usize,
            priority_class: u32,
            scheduling_class: u32,
        }

        #[repr(C)]
        #[derive(Default)]
        struct ExtendedLimitInformation {
            basic_limit_information: BasicLimitInformation,
            io_info: IoCounters,
            process_memory_limit: usize,
            job_memory_limit: usize,
            peak_process_memory_used: usize,
            peak_job_memory_used: usize,
        }

        extern "system" {
            fn CreateJobObjectW(
                lp_job_attributes: *const std::ffi::c_void,
                lp_name: *const u16,
            ) -> std::os::windows::io::RawHandle;
            fn SetInformationJobObject(
                h_job: std::os::windows::io::RawHandle,
                job_object_information_class: i32,
                lp_job_object_information: *const std::ffi::c_void,
                cb_job_object_information_length: u32,
            ) -> i32;
            fn AssignProcessToJobObject(
                h_job: std::os::windows::io::RawHandle,
                h_process: std::os::windows::io::RawHandle,
            ) -> i32;
        }

        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                anyhow::bail!("CreateJobObjectW failed");
            }
            let job_handle = JobHandle { handle: job };
            let mut info = ExtendedLimitInformation::default();
            info.basic_limit_information.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job_handle.handle,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                &info as *const ExtendedLimitInformation as *const std::ffi::c_void,
                std::mem::size_of::<ExtendedLimitInformation>() as u32,
            );
            if ok == 0 {
                anyhow::bail!(
                    "SetInformationJobObject(JOB_OBJECT_EXTENDED_LIMIT_INFORMATION) failed"
                );
            }
            // Silence unused-constant warning for the basic class (kept
            // for documentation of the Win32 layout above).
            let _ = JOB_OBJECT_BASIC_LIMIT_INFORMATION;
            let process_handle = child
                .raw_handle()
                .ok_or_else(|| anyhow::anyhow!("child process handle unavailable"))?;
            let ok = AssignProcessToJobObject(job_handle.handle, process_handle);
            if ok == 0 {
                anyhow::bail!("AssignProcessToJobObject failed");
            }
            Ok(job_handle)
        }
    }
}

#[cfg(windows)]
impl Drop for JobHandle {
    fn drop(&mut self) {
        extern "system" {
            fn CloseHandle(h_object: std::os::windows::io::RawHandle) -> i32;
        }
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
    }
}

/// Non-Windows placeholder so callers stay portable.
#[cfg(not(windows))]
pub struct JobHandle;

// RawHandle is a raw pointer; the job handle is only ever passed to
// CloseHandle on drop and to AssignProcessToJobObject at spawn time,
// so moving/sharing ownership between threads is sound here.
#[cfg(windows)]
unsafe impl Send for JobHandle {}
#[cfg(windows)]
unsafe impl Sync for JobHandle {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmd_launcher_args_are_separate() {
        let args = cmd_launcher_args(
            Path::new(r"C:\Program Files\muse\muse.cmd"),
            &["serve".to_string(), "--no-session-log".to_string()],
        );
        assert_eq!(
            args,
            vec![
                "/d".to_string(),
                "/c".to_string(),
                r"C:\Program Files\muse\muse.cmd".to_string(),
                "serve".to_string(),
                "--no-session-log".to_string(),
            ]
        );
    }

    #[test]
    fn defaults_set_no_auto_update() {
        let env = SpawnEnv::muse_defaults();
        assert_eq!(
            env.set.get("MUSE_NO_AUTO_UPDATE").map(String::as_str),
            Some("1")
        );
        assert!(env
            .remove
            .iter()
            .any(|r| r.eq_ignore_ascii_case("META_API_KEY")));
    }
}
