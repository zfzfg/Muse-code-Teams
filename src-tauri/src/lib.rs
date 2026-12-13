//! Muse-Code-Teams Tauri shell: wires `mct-core` + `mct-mcp` into
//! the desktop app, exposes typed IPC commands to the React
//! frontend, bridges core events to the webview, and owns the
//! system tray + MCP runtime lifecycle.

mod tray;

use anyhow::{Context, Result};
use mct_core::manager::{SpawnAgentRequest, TeamManager};
use mct_core::models::{
    now_rfc3339, AgentDelta, AgentSnapshot, ApprovalItem, AuditEntry, PermissionMode, Team,
    UserInputItem,
};
use mct_core::orchestrator::{DelegationRegistry, OrchestratorService};
use mct_core::settings::{AppSettings, SharedSettings};
use mct_mcp::McpRuntime;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

pub const CORE_EVENT: &str = "mct://core-event";
pub const AGENT_DELTA_EVENT: &str = "mct://agent-delta";
pub const RESYNC_EVENT: &str = "mct://resync";
pub const MCP_STATUS_EVENT: &str = "mct://mcp-status";

#[derive(Clone)]
pub struct AppState {
    pub manager: Arc<TeamManager>,
    pub orchestrator: Arc<OrchestratorService>,
    pub registry: Arc<DelegationRegistry>,
    pub settings: SharedSettings,
    pub mcp: Arc<Mutex<Option<McpRuntime>>>,
    pub mcp_error: Arc<Mutex<Option<String>>>,
    cleanup_done: Arc<AtomicBool>,
}

impl AppState {
    pub fn set_mcp_error(&self, error: Option<String>) {
        *self.mcp_error.lock() = error;
    }

    pub fn mcp_error(&self) -> Option<String> {
        self.mcp_error.lock().clone()
    }
}

impl AppState {
    pub fn is_mcp_enabled(&self) -> bool {
        if let Some(runtime) = self.mcp.lock().as_ref() {
            runtime.is_enabled()
        } else {
            self.settings.read().mcp_enabled
        }
    }

    pub fn mcp_port(&self) -> u16 {
        self.settings.read().mcp_port
    }

    pub fn mcp_url(&self) -> String {
        let port = self
            .mcp
            .lock()
            .as_ref()
            .map(|r| r.port())
            .unwrap_or_else(|| self.mcp_port());
        format!("http://127.0.0.1:{port}/mcp")
    }

    /// Persist + apply the MCP gate state (settings file is the
    /// durable source; the runtime atomic follows immediately).
    pub fn set_mcp_enabled(&self, enabled: bool) -> Result<AppSettings> {
        let updated = {
            let mut guard = self.settings.write();
            guard.mcp_enabled = enabled;
            guard.clone()
        };
        updated.validate()?;
        mct_core::settings::save(&updated)?;
        if let Some(runtime) = self.mcp.lock().as_ref() {
            runtime.set_enabled(enabled);
        }
        self.audit_ui(
            "mcp_toggle",
            None,
            None,
            true,
            Some(format!(
                "MCP {}",
                if enabled { "enabled" } else { "paused" }
            )),
        );
        Ok(updated)
    }

    pub fn current_settings(&self) -> AppSettings {
        self.settings.read().clone()
    }

    pub fn audit_ui(
        &self,
        tool: &str,
        agent_id: Option<String>,
        team_id: Option<String>,
        success: bool,
        message: Option<String>,
    ) {
        self.manager.audit.record(AuditEntry {
            id: String::new(),
            at: now_rfc3339(),
            source: "ui".to_string(),
            tool: tool.to_string(),
            agent_id,
            team_id,
            duration_ms: None,
            success,
            message,
        });
    }

    pub fn status_payload(&self) -> Value {
        json!({
            "enabled": self.is_mcp_enabled(),
            "port": self.mcp_port(),
            "url": self.mcp_url(),
            "active_agents": self.manager.active_count(),
            "pending_approvals": self.manager.approvals.pending_count(),
            "error": self.mcp_error(),
        })
    }
}

#[derive(Debug, Serialize)]
pub struct AppStateDto {
    pub settings: AppSettings,
    pub mcp_enabled: bool,
    pub mcp_error: Option<String>,
    pub mcp_port: u16,
    pub mcp_url: String,
    pub active_agents: usize,
    pub pending_approvals: usize,
    pub teams: Vec<Team>,
    pub agents: Vec<AgentSnapshot>,
}

#[derive(Debug, Deserialize)]
pub struct SpawnUiRequest {
    pub prompt: String,
    pub workspace: String,
    #[serde(default)]
    pub team_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub permission_mode: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PendingApprovalsDto {
    pub approvals: Vec<ApprovalItem>,
    pub user_inputs: Vec<UserInputItem>,
}

#[derive(Debug, Serialize)]
pub struct MusePathProbe {
    pub ok: bool,
    pub resolved_path: Option<String>,
    pub version: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct McpConnectInfo {
    pub url: String,
    pub port: u16,
    pub token_required: bool,
    pub claude_command: String,
    pub remove_command: String,
}

type CmdResult<T> = std::result::Result<T, String>;

fn err<T>(err: anyhow::Error) -> CmdResult<T> {
    Err(format!("{err:#}"))
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[tauri::command]
async fn clear_history(state: State<'_, AppState>) -> CmdResult<()> {
    state.manager.clear_history();
    Ok(())
}

#[tauri::command]
async fn get_app_state(state: State<'_, AppState>) -> CmdResult<AppStateDto> {
    Ok(AppStateDto {
        settings: state.current_settings(),
        mcp_enabled: state.is_mcp_enabled(),
        mcp_error: state.mcp_error(),
        mcp_port: state.mcp_port(),
        mcp_url: state.mcp_url(),
        active_agents: state.manager.active_count(),
        pending_approvals: state.manager.approvals.pending_count(),
        teams: state.manager.list_teams(),
        agents: state.manager.list_agents(None),
    })
}

#[tauri::command]
async fn set_mcp_enabled(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> CmdResult<AppStateDto> {
    state
        .set_mcp_enabled(enabled)
        .map_err(|e| format!("{e:#}"))?;
    tray::refresh_tray(&app);
    let _ = app.emit(MCP_STATUS_EVENT, state.status_payload());
    get_app_state(state).await
}

#[tauri::command]
async fn list_teams(state: State<'_, AppState>) -> CmdResult<Vec<Team>> {
    Ok(state.manager.list_teams())
}

#[tauri::command]
async fn create_team(
    state: State<'_, AppState>,
    name: Option<String>,
    goal: Option<String>,
    workspace: String,
    permission_mode: Option<String>,
) -> CmdResult<Team> {
    let mode = match &permission_mode {
        Some(raw) => Some(
            PermissionMode::parse(raw).ok_or_else(|| format!("invalid permission_mode '{raw}'"))?,
        ),
        None => None,
    };
    let team = state
        .manager
        .create_team(name, goal, PathBuf::from(workspace), mode)
        .map_err(|e| e.to_string())?;
    state.audit_ui("mct_create_team", None, Some(team.id.clone()), true, None);
    Ok(team)
}

#[tauri::command]
async fn list_agents(
    state: State<'_, AppState>,
    team_id: Option<String>,
) -> CmdResult<Vec<AgentSnapshot>> {
    Ok(state.manager.list_agents(team_id.as_deref()))
}

#[tauri::command]
async fn get_agent(
    state: State<'_, AppState>,
    agent_id: String,
) -> CmdResult<Option<AgentSnapshot>> {
    Ok(state.manager.get_agent(&agent_id))
}

#[tauri::command]
async fn spawn_agent_ui(
    state: State<'_, AppState>,
    request: SpawnUiRequest,
) -> CmdResult<AgentSnapshot> {
    let mode = match &request.permission_mode {
        Some(raw) => Some(
            PermissionMode::parse(raw).ok_or_else(|| format!("invalid permission_mode '{raw}'"))?,
        ),
        None => None,
    };
    let workspace_path = PathBuf::from(&request.workspace);
    if !workspace_path.is_dir() {
        return Err(format!(
            "workspace does not exist: {}",
            workspace_path.display()
        ));
    }
    let mut spawn = SpawnAgentRequest::worker(request.prompt, workspace_path);
    spawn.team_id = request.team_id;
    spawn.model_id = request.model;
    spawn.provider_id = request.provider;
    spawn.reasoning_effort = request.reasoning_effort;
    spawn.permission_mode = mode;
    let snap = state
        .manager
        .spawn_agent(spawn)
        .await
        .map_err(|e| format!("{e:#}"))?;
    state.audit_ui(
        "mct_spawn_agent",
        Some(snap.agent_id.clone()),
        Some(snap.team_id.clone()),
        true,
        None,
    );
    Ok(snap)
}

#[tauri::command]
async fn steer_agent(
    state: State<'_, AppState>,
    agent_id: String,
    message: String,
) -> CmdResult<AgentSnapshot> {
    let snap = state
        .manager
        .steer_agent(&agent_id, &message)
        .await
        .map_err(|e| format!("{e:#}"))?;
    state.audit_ui(
        "mct_steer_agent",
        Some(agent_id),
        Some(snap.team_id.clone()),
        true,
        None,
    );
    Ok(snap)
}

#[tauri::command]
async fn stop_agent(state: State<'_, AppState>, agent_id: String) -> CmdResult<AgentSnapshot> {
    let snap = state
        .manager
        .stop_agent(&agent_id)
        .await
        .map_err(|e| format!("{e:#}"))?;
    state.audit_ui(
        "mct_stop_agent",
        Some(agent_id),
        Some(snap.team_id.clone()),
        true,
        None,
    );
    Ok(snap)
}

#[tauri::command]
async fn stop_all_agents(state: State<'_, AppState>) -> CmdResult<Vec<AgentSnapshot>> {
    state.manager.shutdown_all().await;
    state.audit_ui("mct_stop_all_agents", None, None, true, None);
    Ok(state.manager.list_agents(None))
}

#[tauri::command]
async fn list_models(
    state: State<'_, AppState>,
    force_refresh: Option<bool>,
) -> CmdResult<Vec<mct_msp::ModelEntry>> {
    state
        .manager
        .list_models(force_refresh.unwrap_or(false))
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn get_pending_approvals(state: State<'_, AppState>) -> CmdResult<PendingApprovalsDto> {
    Ok(PendingApprovalsDto {
        approvals: state.manager.approvals.pending_approvals(),
        user_inputs: state.manager.approvals.pending_user_inputs(),
    })
}

#[tauri::command]
async fn decide_approval(
    state: State<'_, AppState>,
    approval_id: String,
    choice_id: Option<String>,
    allow: Option<bool>,
    feedback: Option<String>,
) -> CmdResult<ApprovalItem> {
    let result = match choice_id {
        Some(choice) => {
            state
                .manager
                .decide_approval(&approval_id, &choice, feedback.as_deref())
                .await
        }
        None => {
            state
                .manager
                .decide_approval_auto(&approval_id, allow.unwrap_or(true), feedback.as_deref())
                .await
        }
    };
    match result {
        Ok(item) => {
            state.audit_ui(
                "approval_decide",
                Some(item.agent_id.clone()),
                None,
                true,
                Some(approval_id.clone()),
            );
            Ok(item)
        }
        Err(e) => err(e),
    }
}

#[tauri::command]
async fn answer_user_input(
    state: State<'_, AppState>,
    user_input_id: String,
    answers: Value,
) -> CmdResult<UserInputItem> {
    match state
        .manager
        .answer_user_input(&user_input_id, answers)
        .await
    {
        Ok(item) => {
            state.audit_ui(
                "user_input_answer",
                Some(item.agent_id.clone()),
                None,
                true,
                Some(user_input_id.clone()),
            );
            Ok(item)
        }
        Err(e) => err(e),
    }
}

#[tauri::command]
async fn get_audit_log(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> CmdResult<Vec<AuditEntry>> {
    Ok(state.manager.audit.recent(limit.unwrap_or(200)))
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> CmdResult<AppSettings> {
    Ok(state.current_settings())
}

#[tauri::command]
async fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> CmdResult<AppSettings> {
    settings.validate().map_err(|e| format!("{e:#}"))?;
    let old_port = state.mcp_port();
    let autostart = settings.autostart;
    {
        let mut guard = state.settings.write();
        *guard = settings.clone();
    }
    mct_core::settings::save(&settings).map_err(|e| format!("{e:#}"))?;
    if let Some(runtime) = state.mcp.lock().as_ref() {
        runtime.set_enabled(settings.mcp_enabled);
    }
    // Autostart via the plugin (login item / Run registry key).
    let launcher = app.autolaunch();
    let _ = if autostart {
        launcher.enable()
    } else {
        launcher.disable()
    };

    // Port changes require rebinding the MCP listener.
    if settings.mcp_port != old_port {
        let old_runtime = state.mcp.lock().take();
        if let Some(runtime) = old_runtime {
            runtime.shutdown().await;
        }
        match McpRuntime::start(
            state.manager.clone(),
            state.orchestrator.clone(),
            state.registry.clone(),
            state.settings.clone(),
            settings.mcp_port,
        )
        .await
        {
            Ok(runtime) => {
                *state.mcp.lock() = Some(runtime);
                state.set_mcp_error(None);
            }
            Err(e) => {
                let message = format!("{e:#}");
                state.set_mcp_error(Some(message.clone()));
                let _ = app.emit(MCP_STATUS_EVENT, state.status_payload());
                state.audit_ui("mcp_restart", None, None, false, Some(message));
                return Err(format!(
                    "failed to restart MCP server on port {}: {e:#}",
                    settings.mcp_port
                ));
            }
        }
    }
    tray::refresh_tray(&app);
    let _ = app.emit(MCP_STATUS_EVENT, state.status_payload());
    state.audit_ui("settings_save", None, None, true, None);
    Ok(state.current_settings())
}

#[tauri::command]
async fn open_workspace(path: String) -> CmdResult<()> {
    let dir = PathBuf::from(&path);
    if !dir.is_dir() {
        return Err(format!("workspace does not exist: {path}"));
    }
    #[cfg(windows)]
    let program = "explorer.exe";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("failed to open workspace {path}: {e}"))?;
    Ok(())
}

#[tauri::command]
async fn test_muse_path(path: Option<String>) -> CmdResult<MusePathProbe> {
    let configured = path.filter(|s| !s.trim().is_empty());
    let binary = match mct_msp::locator::resolve_muse_binary(configured.as_deref()) {
        Ok(bin) => bin,
        Err(e) => {
            return Ok(MusePathProbe {
                ok: false,
                resolved_path: None,
                version: None,
                error: Some(format!("{e:#}")),
            })
        }
    };
    let resolved = binary.to_string_lossy().into_owned();
    match probe_version(&binary).await {
        Ok(version) => Ok(MusePathProbe {
            ok: true,
            resolved_path: Some(resolved),
            version: Some(version),
            error: None,
        }),
        Err(e) => Ok(MusePathProbe {
            ok: false,
            resolved_path: Some(resolved),
            version: None,
            error: Some(format!("{e:#}")),
        }),
    }
}

async fn probe_version(binary: &std::path::Path) -> Result<String> {
    use std::process::Stdio;
    let is_cmd = binary
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
        .unwrap_or(false);
    let mut command = if is_cmd {
        let comspec = std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into());
        let mut c = tokio::process::Command::new(comspec);
        c.args(mct_msp::process::cmd_launcher_args(
            binary,
            &["--version".to_string()],
        ));
        c
    } else {
        let mut c = tokio::process::Command::new(binary);
        c.arg("--version");
        c
    };
    #[cfg(windows)]
    command.creation_flags(mct_msp::process::CREATE_NO_WINDOW);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = tokio::time::timeout(std::time::Duration::from_secs(15), command.output())
        .await
        .context("muse --version timed out")??;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    anyhow::ensure!(!text.is_empty(), "muse --version produced no output");
    Ok(text.lines().next().unwrap_or(&text).to_string())
}

#[tauri::command]
async fn get_mcp_connect_info(state: State<'_, AppState>) -> CmdResult<McpConnectInfo> {
    let settings = state.current_settings();
    let url = state.mcp_url();
    let mut command = format!("claude mcp add --transport http --scope user muse-code-teams {url}");
    if let Some(token) = settings.bearer_token_value() {
        command.push_str(&format!(" --header \"Authorization: Bearer {token}\""));
    }
    Ok(McpConnectInfo {
        url,
        port: settings.mcp_port,
        token_required: settings.bearer_token_value().is_some(),
        claude_command: command,
        remove_command: "claude mcp remove --scope user muse-code-teams".to_string(),
    })
}

#[derive(Debug, Deserialize)]
pub struct DelegateUiRequest {
    pub goal: String,
    pub workspace: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub permission_mode: Option<String>,
    #[serde(default)]
    pub max_workers: Option<usize>,
}

#[tauri::command]
async fn delegate_orchestration_ui(
    state: State<'_, AppState>,
    request: DelegateUiRequest,
) -> CmdResult<Value> {
    let mode = match &request.permission_mode {
        Some(raw) => Some(
            PermissionMode::parse(raw).ok_or_else(|| format!("invalid permission_mode '{raw}'"))?,
        ),
        None => None,
    };
    if !PathBuf::from(&request.workspace).is_dir() {
        return Err(format!("workspace does not exist: {}", request.workspace));
    }
    let handle = state
        .orchestrator
        .delegate(
            mct_core::orchestrator::DelegateRequest {
                goal: request.goal,
                workspace: PathBuf::from(request.workspace),
                name: request.name,
                model_id: request.model,
                reasoning_effort: request.reasoning_effort,
                permission_mode: mode,
                max_workers: request.max_workers.unwrap_or(4),
                provider_override: None,
                no_session_log: false,
            },
            false,
        )
        .await
        .map_err(|e| format!("{e:#}"))?;
    state.audit_ui(
        "mct_delegate_orchestration",
        Some(handle.orchestrator_agent_id.clone()),
        Some(handle.team_id.clone()),
        true,
        None,
    );
    Ok(json!({
        "team_id": handle.team_id,
        "orchestrator_agent_id": handle.orchestrator_agent_id,
        "orchestrator": serde_json::to_value(&handle.orchestrator).unwrap_or(Value::Null),
    }))
}

// ---------------------------------------------------------------------------
// App entry
// ---------------------------------------------------------------------------

pub fn run() {
    let settings = mct_core::settings::load();
    let (manager, shared, _events) = mct_core::build_core(settings);
    let registry = Arc::new(DelegationRegistry::new());
    let orchestrator = Arc::new(OrchestratorService::new(manager.clone(), registry.clone()));
    let state = AppState {
        manager: manager.clone(),
        orchestrator: orchestrator.clone(),
        registry: registry.clone(),
        settings: shared.clone(),
        mcp: Arc::new(Mutex::new(None)),
        mcp_error: Arc::new(Mutex::new(None)),
        cleanup_done: Arc::new(AtomicBool::new(false)),
    };
    let bridge_state = state.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            clear_history,
            set_mcp_enabled,
            list_teams,
            create_team,
            list_agents,
            get_agent,
            spawn_agent_ui,
            steer_agent,
            stop_agent,
            stop_all_agents,
            list_models,
            get_pending_approvals,
            decide_approval,
            answer_user_input,
            get_audit_log,
            get_settings,
            save_settings,
            test_muse_path,
            open_workspace,
            get_mcp_connect_info,
            delegate_orchestration_ui,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Event bridge: core broadcast -> webview events, with
            // coalescing. Token deltas are buffered per agent for
            // 50 ms and emitted as one `mct://agent-delta`; full
            // snapshots are throttled to 100 ms per agent (last wins).
            let mut rx = bridge_state.manager.subscribe();
            let bridge_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                use std::collections::HashMap;
                use std::time::Instant as StdInstant;
                let mut delta_buf: HashMap<String, AgentDelta> = HashMap::new();
                let mut snap_buf: HashMap<String, mct_core::CoreEvent> = HashMap::new();
                let mut last_snap_emit: HashMap<String, StdInstant> = HashMap::new();
                let mut tick = tokio::time::interval(std::time::Duration::from_millis(50));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                loop {
                    tokio::select! {
                        recv = rx.recv() => {
                            match recv {
                                Ok(event) => {
                                    if event.kind == "agent-delta" {
                                        if let Some(delta) = event.delta.clone() {
                                            let entry = delta_buf.entry(delta.agent_id.clone())
                                                .or_insert_with(|| delta.clone());
                                            if entry.agent_id == delta.agent_id && entry.seq != delta.seq {
                                                if let Some(text) = &delta.output_append {
                                                    entry.output_append.get_or_insert_with(String::new).push_str(text);
                                                }
                                                if let Some(text) = &delta.reasoning_append {
                                                    entry.reasoning_append.get_or_insert_with(String::new).push_str(text);
                                                }
                                                if delta.status.is_some() {
                                                    entry.status = delta.status;
                                                }
                                                entry.seq = delta.seq;
                                                if entry.item_id.is_none() {
                                                    entry.item_id = delta.item_id.clone();
                                                }
                                            }
                                        }
                                    } else if event.kind == "agent-updated" {
                                        if let Some(agent) = &event.agent {
                                            let id = agent.agent_id.clone();
                                            let due = last_snap_emit.get(&id)
                                                .map(|t| t.elapsed() >= std::time::Duration::from_millis(100))
                                                .unwrap_or(true);
                                            if due {
                                                last_snap_emit.insert(id, StdInstant::now());
                                                let _ = bridge_handle.emit(CORE_EVENT, event);
                                            } else {
                                                snap_buf.insert(id, event);
                                            }
                                        } else {
                                            let _ = bridge_handle.emit(CORE_EVENT, event);
                                        }
                                    } else {
                                        let is_approval = event.kind == "approval-updated";
                                        let _ = bridge_handle.emit(CORE_EVENT, event);
                                        if is_approval {
                                            tray::refresh_tray(&bridge_handle);
                                        }
                                    }
                                }
                                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                                    // AP-14: tell the frontend to resync
                                    // instead of silently dropping events.
                                    let _ = bridge_handle.emit(RESYNC_EVENT, serde_json::json!({}));
                                    continue;
                                }
                                Err(_) => break,
                            }
                        }
                        _ = tick.tick() => {
                            if !delta_buf.is_empty() {
                                for (_, delta) in delta_buf.drain() {
                                    let _ = bridge_handle.emit(AGENT_DELTA_EVENT, delta);
                                }
                            }
                            if !snap_buf.is_empty() {
                                let ready: Vec<String> = snap_buf.iter()
                                    .filter(|(id, _)| last_snap_emit.get(*id)
                                        .map(|t| t.elapsed() >= std::time::Duration::from_millis(100))
                                        .unwrap_or(true))
                                    .map(|(id, _)| id.clone())
                                    .collect();
                                for id in ready {
                                    if let Some(event) = snap_buf.remove(&id) {
                                        last_snap_emit.insert(id, StdInstant::now());
                                        let _ = bridge_handle.emit(CORE_EVENT, event);
                                    }
                                }
                            }
                        }
                    }
                }
            });

            // MCP runtime (always bound; the gate decides admission).
            let mcp_state = bridge_state.clone();
            let mcp_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                let port = mcp_state.mcp_port();
                match McpRuntime::start(
                    mcp_state.manager.clone(),
                    mcp_state.orchestrator.clone(),
                    mcp_state.registry.clone(),
                    mcp_state.settings.clone(),
                    port,
                )
                .await
                {
                    Ok(runtime) => {
                        tracing::info!(port, url = %runtime.url(), "MCP server listening");
                        mcp_state.set_mcp_error(None);
                        *mcp_state.mcp.lock() = Some(runtime);
                        let _ = mcp_handle.emit(MCP_STATUS_EVENT, mcp_state.status_payload());
                        tray::refresh_tray(&mcp_handle);
                    }
                    Err(err) => {
                        tracing::error!(error = %err, port, "failed to start MCP server");
                        let message = format!("{err:#}");
                        mcp_state.set_mcp_error(Some(message.clone()));
                        let _ = mcp_handle.emit(MCP_STATUS_EVENT, mcp_state.status_payload());
                        mcp_state.audit_ui("mcp_start", None, None, false, Some(message));
                    }
                }
            });

            if let Err(err) = tray::setup_tray(&handle) {
                tracing::error!(error = %err, "failed to set up system tray");
            }
            let _ = handle.emit(MCP_STATUS_EVENT, bridge_state.status_payload());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                if state.current_settings().minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Muse-Code-Teams");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            let state = app_handle.state::<AppState>().inner().clone();
            if state.cleanup_done.swap(true, Ordering::SeqCst) {
                return;
            }
            api.prevent_exit();
            let handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                state.manager.shutdown_all().await;
                let runtime = state.mcp.lock().take();
                if let Some(runtime) = runtime {
                    runtime.shutdown().await;
                }
                handle.exit(0);
            });
        }
    });
}
