//! Muse CLI binary resolution: explicit config -> PATH (PATHEXT aware)
//! -> `%LOCALAPPDATA%\Programs\muse\muse.cmd` fallback.

use anyhow::Result;
use std::path::PathBuf;

/// Candidate executable names in PATHEXT priority order.
fn pathext_extensions() -> Vec<String> {
    let raw = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
    let mut exts: Vec<String> = raw
        .split(';')
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    for preferred in ["cmd", "exe", "bat"] {
        if !exts.iter().any(|e| e == preferred) {
            exts.push(preferred.to_string());
        }
    }
    exts
}

/// Search `PATH` for `muse` honouring PATHEXT, like CreateProcess does.
pub fn find_on_path() -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let exts = pathext_extensions();
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        // Bare name first (explicit .exe/.cmd), then PATHEXT variants.
        let bare = dir.join("muse");
        if bare.is_file() {
            return Some(bare);
        }
        for ext in &exts {
            let candidate = dir.join(format!("muse.{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let exe_candidate = dir.join("muse.exe");
        if exe_candidate.is_file() {
            return Some(exe_candidate);
        }
    }
    None
}

/// Windows install fallback used by the official installer.
pub fn windows_fallback() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    let candidate = PathBuf::from(local)
        .join("Programs")
        .join("muse")
        .join("muse.cmd");
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}

/// Resolve the Muse binary to spawn. `configured` wins when it exists;
/// a configured path that does not exist is an error so misconfiguration
/// surfaces instead of silently spawning a different CLI.
pub fn resolve_muse_binary(configured: Option<&str>) -> Result<PathBuf> {
    if let Some(cfg) = configured.map(str::trim).filter(|s| !s.is_empty()) {
        let path = PathBuf::from(cfg);
        if path.is_file() {
            return Ok(path);
        }
        // Allow a bare name in config ("muse") to resolve through PATH.
        if !cfg.contains(['\\', '/']) {
            if let Some(found) = find_on_path() {
                return Ok(found);
            }
        }
        anyhow::bail!("configured Muse CLI path does not exist: {cfg}");
    }
    if let Some(found) = find_on_path() {
        return Ok(found);
    }
    if let Some(fallback) = windows_fallback() {
        return Ok(fallback);
    }
    anyhow::bail!(
        "could not locate the Muse CLI: not on PATH and {} not found; \
         configure the path in MCT settings",
        std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "<LOCALAPPDATA>".to_string())
    )
}

/// Locate without failing; used by settings probes and tests.
pub fn locate_muse_binary(configured: Option<&str>) -> Option<PathBuf> {
    resolve_muse_binary(configured).ok()
}

/// Canonical display path for error messages.
pub fn display_path(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

pub fn check_binary_exists(path: &std::path::Path) -> Result<()> {
    anyhow::ensure!(
        path.is_file(),
        "Muse CLI binary not found: {}",
        display_path(path)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pathext_includes_cmd_and_exe() {
        let exts = pathext_extensions();
        assert!(exts.iter().any(|e| e == "cmd"));
        assert!(exts.iter().any(|e| e == "exe"));
    }

    #[test]
    fn fallback_shape_is_muse_cmd() {
        if let Some(fallback) = windows_fallback() {
            assert!(fallback.ends_with("muse.cmd"));
        }
    }
}
