//! `TeamManager`: owns teams and live Muse agents (one MSP host
//! process per agent), streams their output into snapshots, and
//! brokers approvals/user-input between agents and the UI queue.

use crate::approvals::ApprovalQueue;
use crate::models::{
    now_rfc3339, AgentDelta, AgentRole, AgentSnapshot, AgentStatus, ApprovalChoiceView,
    ApprovalItem, ApprovalStatus, CoreEvent, PermissionMode, Team, TimelineItem, ToolCallRecord,
    UserInputItem,
};
use crate::settings::{AppSettings, SharedSettings};
use crate::storage::{AuditStore, HistoryStore};
use anyhow::{Context, Result};
use mct_msp::client::{ConnectConfig, MspConnection};
use mct_msp::protocol::{
    find_model, new_uuid_v7, validate_reasoning_effort, ModelEntry, VALID_EFFORTS,
};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

pub const DEFAULT_EFFORT: &str = "high";

#[derive(Debug, Clone)]
pub struct SpawnAgentRequest {
    pub team_id: Option<String>,
    pub role: AgentRole,
    pub prompt: String,
    pub workspace: PathBuf,
    pub model_id: Option<String>,
    pub provider_id: Option<String>,
    pub reasoning_effort: Option<String>,
    pub permission_mode: Option<PermissionMode>,
    pub parent_agent_id: Option<String>,
    /// `SessionConfig.mcpServers` map injected at `session/start`
    /// (delegated orchestrator only).
    pub session_mcp_servers: Option<Value>,
    /// Extra developer instructions prepended as first text part.
    pub developer_prefix: Option<String>,
    /// Host-level `--provider` override (tests use `echo`).
    pub provider_override: Option<String>,
    pub no_session_log: bool,
    pub result_schema: Option<Value>,
    pub run_timeout: Option<Duration>,
}

impl SpawnAgentRequest {
    pub fn worker(prompt: impl Into<String>, workspace: PathBuf) -> Self {
        Self {
            team_id: None,
            role: AgentRole::Worker,
            prompt: prompt.into(),
            workspace,
            model_id: None,
            provider_id: None,
            reasoning_effort: None,
            permission_mode: None,
            parent_agent_id: None,
            session_mcp_servers: None,
            developer_prefix: None,
            provider_override: None,
            no_session_log: false,
            result_schema: None,
            run_timeout: None,
        }
    }
}

pub struct AgentEntry {
    pub snapshot: Mutex<AgentSnapshot>,
    pub connection: Arc<MspConnection>,
    pub turn_id: Mutex<Option<String>>,
    pub item_kinds: Mutex<HashMap<String, String>>,
    pub item_deltas: Mutex<HashSet<String>>,
    /// Monotonic delta sequence; stamped onto snapshots/deltas.
    pub seq: std::sync::atomic::AtomicU64,
    finished: AtomicBool,
    validator: Option<jsonschema::Validator>,
    close_after_turn: bool,
}

impl AgentEntry {
    fn snapshot(&self) -> AgentSnapshot {
        let mut snap = self.snapshot.lock().clone();
        snap.seq = self.seq.load(Ordering::SeqCst);
        snap
    }

    fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn update<F: FnOnce(&mut AgentSnapshot)>(&self, f: F) {
        let mut guard = self.snapshot.lock();
        f(&mut guard);
        guard.updated_at = now_rfc3339();
    }
}

type ModelsCache = Arc<Mutex<Option<(Instant, Vec<ModelEntry>)>>>;

#[derive(Debug)]
pub enum SpawnError {
    UnknownTeam(String),
    Capacity(usize, usize),
    Rejected,
    OutsideWorkspace,
    Draining,
    QueueTimeout,
}
impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownTeam(id) => write!(f, "team {id} not found"),
            Self::Capacity(n, max) => write!(f, "concurrency limit reached ({n}/{max} agents)"),
            Self::Rejected => write!(
                f,
                "request conflicts with server model, provider, effort or permission policy"
            ),
            Self::OutsideWorkspace => write!(f, "workspace outside team root"),
            Self::QueueTimeout => write!(f, "timeout waiting for a free agent slot"),
            Self::Draining => write!(f, "server draining"),
        }
    }
}
impl std::error::Error for SpawnError {}

#[derive(Default)]
struct Slots {
    used: AtomicUsize,
    available: tokio::sync::Notify,
    queue: tokio::sync::Mutex<()>,
}
impl Slots {
    fn release(&self) {
        self.used.fetch_sub(1, Ordering::SeqCst);
        self.available.notify_one();
    }
}

struct Reservation(Option<Arc<Slots>>);
impl Drop for Reservation {
    fn drop(&mut self) {
        if let Some(count) = &self.0 {
            count.release();
        }
    }
}

#[derive(Default)]
pub struct HostPolicy {
    pub close_after_turn: bool,
    pub restrict_workspace: bool,
    pub pinned_model: Option<String>,
    pub team_dir: Option<PathBuf>,
    pub list_output: bool,
}

pub struct TeamManager {
    policy: std::sync::OnceLock<HostPolicy>,
    draining: AtomicBool,
    settings: SharedSettings,
    teams: Mutex<HashMap<String, Team>>,
    agents: Mutex<HashMap<String, Arc<AgentEntry>>>,
    pub approvals: Arc<ApprovalQueue>,
    pub audit: Arc<AuditStore>,
    pub history: Arc<HistoryStore>,
    events: broadcast::Sender<CoreEvent>,
    active_count: Arc<Slots>,
    models_cache: ModelsCache,
}

impl TeamManager {
    pub fn new(
        settings: SharedSettings,
        approvals: Arc<ApprovalQueue>,
        audit: Arc<AuditStore>,
        history: Arc<HistoryStore>,
        events: broadcast::Sender<CoreEvent>,
    ) -> Self {
        Self {
            settings,
            policy: Default::default(),
            draining: AtomicBool::new(false),
            teams: Mutex::new(HashMap::new()),
            agents: Mutex::new(HashMap::new()),
            approvals,
            audit,
            history,
            events,
            active_count: Arc::default(),
            models_cache: Arc::new(Mutex::new(None)),
        }
    }

    pub fn configure_host(&self, policy: HostPolicy) -> Result<()> {
        let mut teams = self.teams.lock();
        let mut loaded = Vec::new();
        if let Some(dir) = &policy.team_dir {
            std::fs::create_dir_all(dir)?;
            for item in std::fs::read_dir(dir)? {
                let path = item?.path();
                if path.extension().is_some_and(|ext| ext == "json") {
                    let team: Team = serde_json::from_slice(&std::fs::read(&path)?)
                        .with_context(|| format!("invalid team {}", path.display()))?;
                    loaded.push(team);
                }
            }
        }
        anyhow::ensure!(self.policy.set(policy).is_ok(), "host already configured");
        for team in loaded {
            teams.insert(team.id.clone(), team);
        }
        Ok(())
    }
    pub fn drain(&self) {
        self.draining.store(true, Ordering::SeqCst);
        self.active_count.available.notify_one();
    }
    pub fn serve_count(&self) -> usize {
        self.agents
            .lock()
            .values()
            .filter(|e| !e.connection.shutdown_complete())
            .count()
    }
    pub fn settings(&self) -> AppSettings {
        self.settings.read().clone()
    }

    pub fn shared_settings(&self) -> SharedSettings {
        self.settings.clone()
    }

    pub fn events(&self) -> broadcast::Sender<CoreEvent> {
        self.events.clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.events.subscribe()
    }

    pub fn active_count(&self) -> usize {
        self.active_count.used.load(Ordering::SeqCst)
    }

    fn emit_agent(&self, snapshot: AgentSnapshot) {
        let _ = self.events.send(CoreEvent::agent_updated(snapshot));
    }

    // -- teams ------------------------------------------------------------

    fn save_team(&self, team: &Team) -> Result<()> {
        if let Some(dir) = self.policy.get().and_then(|p| p.team_dir.as_ref()) {
            let path = dir.join(format!("{}.json", team.id));
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, serde_json::to_vec(team)?)?;
            std::fs::rename(tmp, path)?;
        }
        Ok(())
    }

    pub fn create_team(
        &self,
        name: Option<String>,
        goal: Option<String>,
        workspace: PathBuf,
        permission_mode: Option<PermissionMode>,
    ) -> Result<Team> {
        let team = Team {
            id: new_uuid_v7(),
            name: name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Team".to_string()),
            goal,
            workspace: workspace.to_string_lossy().into_owned(),
            permission_mode: permission_mode
                .unwrap_or_else(|| self.settings().default_permission_mode),
            created_at: now_rfc3339(),
        };
        self.save_team(&team)?;
        self.teams.lock().insert(team.id.clone(), team.clone());
        let _ = self.events.send(CoreEvent {
            kind: "team-updated".to_string(),
            agent_id: None,
            team_id: Some(team.id.clone()),
            agent: None,
            approval: None,
            user_input: None,
            audit: None,
            message: Some(team.name.clone()),
            delta: None,
            at: now_rfc3339(),
        });
        Ok(team)
    }

    pub fn get_team(&self, team_id: &str) -> Option<Team> {
        self.teams.lock().get(team_id).cloned()
    }

    pub fn list_teams(&self) -> Vec<Team> {
        let mut teams: Vec<Team> = self.teams.lock().values().cloned().collect();
        teams.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        teams
    }

    fn ensure_default_team(&self, workspace: &std::path::Path) -> Result<Team> {
        let mut teams = self.teams.lock();
        if let Some(existing) = teams
            .values()
            .find(|t| t.name == "Default Team" && std::path::Path::new(&t.workspace) == workspace)
        {
            return Ok(existing.clone());
        }
        let team = Team {
            id: new_uuid_v7(),
            name: "Default Team".to_string(),
            goal: None,
            workspace: workspace.to_string_lossy().into_owned(),
            permission_mode: self.settings().default_permission_mode,
            created_at: now_rfc3339(),
        };
        self.save_team(&team)?;
        teams.insert(team.id.clone(), team.clone());
        Ok(team)
    }

    // -- models -------------------------------------------------------------

    /// Catalog with a 5-minute cache; provider override `echo` skips it.
    pub async fn list_models(&self, force_refresh: bool) -> Result<Vec<ModelEntry>> {
        if !force_refresh {
            if let Some((at, models)) = self.models_cache.lock().as_ref() {
                if at.elapsed() < Duration::from_secs(300) {
                    return Ok(models.clone());
                }
            }
        }
        let configured = self.settings().muse_path;
        let mut models = mct_msp::catalog::fetch_models(configured.as_deref(), None)
            .await
            .context("failed to load Muse model catalog")?;
        if let Some(pin) = self.policy.get().and_then(|p| p.pinned_model.as_ref()) {
            models.retain(|e| &e.model_id == pin && e.provider_id.as_deref() == Some("meta"));
        }
        *self.models_cache.lock() = Some((Instant::now(), models.clone()));
        Ok(models)
    }

    async fn resolve_model(
        &self,
        request: &SpawnAgentRequest,
    ) -> Result<(Option<ModelEntry>, String)> {
        let effort = request
            .reasoning_effort
            .clone()
            .unwrap_or_else(|| DEFAULT_EFFORT.to_string());
        if request.provider_override.as_deref() == Some("echo") {
            anyhow::ensure!(
                VALID_EFFORTS.contains(&effort.as_str()),
                "unknown reasoning effort '{effort}'"
            );
            return Ok((None, effort));
        }
        let entry = match &request.model_id {
            Some(model_id) => {
                // Best-effort catalog lookup: a catalog failure must not
                // block spawning, but the meta/none rule is always enforced.
                let catalog = self.list_models(false).await.ok();
                catalog.and_then(|models| find_model(&models, model_id).cloned())
            }
            None => None,
        };
        if let Some(found) = &entry {
            let effective = if request.reasoning_effort.is_some() {
                effort.clone()
            } else if let Some(def) = &found.default_reasoning_effort {
                def.clone()
            } else {
                effort.clone()
            };
            mct_msp::validate_effort_for_model(found, &effective)
                .with_context(|| format!("model {}", found.model_id))?;
            return Ok((entry, effective));
        }
        let provider = request.provider_id.as_deref().or(Some("meta"));
        validate_reasoning_effort(provider, &effort, None)?;
        Ok((entry, effort))
    }

    // -- spawning -------------------------------------------------------------

    fn reserve_slot(&self, limit: usize) -> Result<Reservation> {
        self.active_count
            .used
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < limit).then_some(n + 1)
            })
            .map_err(|n| SpawnError::Capacity(n, limit))?;
        let slot = Reservation(Some(self.active_count.clone()));
        if self.draining.load(Ordering::SeqCst) {
            return Err(SpawnError::Draining.into());
        }
        Ok(slot)
    }

    async fn wait_slot(&self, timeout: Duration) -> Result<Reservation> {
        tokio::time::timeout(timeout, async {
            // Tokio's FIFO lock orders waiters and drops cancelled requests.
            let _head = self.active_count.queue.lock().await;
            loop {
                if self.draining.load(Ordering::SeqCst) {
                    return Err(SpawnError::Draining.into());
                }
                match self.reserve_slot(self.settings().max_concurrent_agents) {
                    Ok(slot) => return Ok(slot),
                    Err(e)
                        if matches!(
                            e.downcast_ref::<SpawnError>(),
                            Some(SpawnError::Capacity(..))
                        ) => {}
                    Err(e) => return Err(e),
                }
                tokio::select! {
                    _=self.active_count.available.notified()=>{},
                    // Shared desktop settings may raise the limit without a release.
                    _=tokio::time::sleep(Duration::from_secs(1))=>{},
                }
            }
        })
        .await
        .map_err(|_| SpawnError::QueueTimeout)?
    }

    pub async fn spawn_agent(&self, request: SpawnAgentRequest) -> Result<AgentSnapshot> {
        self.spawn_with_options(request, None, None).await
    }

    pub async fn spawn_with_options(
        &self,
        mut request: SpawnAgentRequest,
        queue: Option<Duration>,
        resume_agent: Option<&str>,
    ) -> Result<AgentSnapshot> {
        let settings = self.settings();
        let mut slot = match queue {
            Some(timeout) => self.wait_slot(timeout).await?,
            None => self.reserve_slot(settings.max_concurrent_agents)?,
        };
        let team = match &request.team_id {
            Some(id) => self
                .get_team(id)
                .ok_or_else(|| SpawnError::UnknownTeam(id.clone()))?,
            None => self.ensure_default_team(&request.workspace)?,
        };
        let permission_mode = request.permission_mode.unwrap_or(team.permission_mode);
        if let Some(policy) = self.policy.get() {
            if policy.restrict_workspace {
                request.workspace = request.workspace.canonicalize()?;
                if !request
                    .workspace
                    .starts_with(PathBuf::from(&team.workspace).canonicalize()?)
                {
                    return Err(SpawnError::OutsideWorkspace.into());
                }
            }
            if let Some(pin) = &policy.pinned_model {
                if request.model_id.as_ref().is_some_and(|id| id != pin)
                    || request
                        .provider_id
                        .iter()
                        .chain(&request.provider_override)
                        .any(|p| p != "meta")
                    || request
                        .reasoning_effort
                        .as_deref()
                        .is_some_and(|e| e != "max")
                    || permission_mode != settings.default_permission_mode
                {
                    return Err(SpawnError::Rejected.into());
                }
                request.model_id = Some(pin.clone());
                request.provider_id = Some("meta".into());
                request.reasoning_effort = Some("max".into());
            }
        }
        let resume = if let Some(id) = resume_agent {
            let previous = self.get_agent(id).context("unknown resume agent")?;
            anyhow::ensure!(
                previous.role == AgentRole::Worker
                    && previous.status.is_terminal()
                    && previous.team_id == team.id
                    && !request.no_session_log,
                "resume requires a finished worker from the same team and durable storage"
            );
            anyhow::ensure!(
                PathBuf::from(&previous.workspace).canonicalize()?
                    == request.workspace.canonicalize()?
                    && previous.permission_mode == permission_mode
                    && request
                        .model_id
                        .as_ref()
                        .is_none_or(|v| Some(v) == previous.model_id.as_ref())
                    && request
                        .provider_id
                        .as_ref()
                        .is_none_or(|v| Some(v) == previous.provider_id.as_ref()),
                "resume requires unchanged workspace, model, provider and permissions"
            );
            request.model_id = previous.model_id;
            request.provider_id = previous.provider_id;
            request.reasoning_effort = request.reasoning_effort.or(previous.reasoning_effort);
            Some(previous.session_id)
        } else {
            None
        };
        let task_bytes = request.prompt.len();
        let validator = if let Some(schema) = &request.result_schema {
            let v = jsonschema::validator_for(schema)
                .map_err(|e| anyhow::anyhow!("invalid result_schema: {e}"))?;
            request.prompt.push_str(&format!(
                "\nReturn only JSON matching this schema: {schema}"
            ));
            Some(v)
        } else {
            None
        };
        let (model_entry, effort) = self.resolve_model(&request).await?;
        if self.policy.get().is_some_and(|p| p.pinned_model.is_some()) && model_entry.is_none() {
            return Err(SpawnError::Rejected.into());
        }

        let binary = mct_msp::locator::resolve_muse_binary(settings.muse_path.as_deref())
            .context("cannot locate Muse CLI")?;

        let mut serve_args: Vec<String> = vec!["serve".to_string()];
        let provider_override = request.provider_override.clone().or_else(|| {
            let candidate = model_entry
                .as_ref()
                .and_then(|e| e.provider_id.clone())
                .or_else(|| request.provider_id.clone());
            candidate.filter(|p| matches!(p.as_str(), "echo" | "meta" | "local"))
        });
        if let Some(provider) = &provider_override {
            serve_args.push("--provider".to_string());
            serve_args.push(provider.clone());
        }
        for flag in permission_mode.serve_flags() {
            serve_args.push(flag);
        }
        if request.no_session_log {
            serve_args.push("--no-session-log".to_string());
        }

        let wants_mcp = request.session_mcp_servers.is_some();
        let mut config = ConnectConfig::for_binary(binary, request.workspace.clone(), serve_args);
        if wants_mcp {
            config = config.with_session_mcp();
        }
        let connection =
            MspConnection::connect(config).context("failed to start muse serve host")?;

        let init = match connection.initialize().await {
            Ok(info) => info,
            Err(err) => {
                connection.shutdown().await;
                return Err(err).context("MSP initialize failed");
            }
        };
        if wants_mcp && !init.granted_capabilities.iter().any(|c| c == "sessionMcp") {
            tracing::warn!(
                granted = ?init.granted_capabilities,
                "sessionMcp capability was not granted; delegated tools will be unavailable"
            );
        }

        let session_id = resume.clone().unwrap_or_else(new_uuid_v7);
        let mut extra = json!({});
        if let Some(entry) = &model_entry {
            extra["modelId"] = json!(entry.model_id);
            if let Some(provider) = &entry.provider_id {
                extra["providerId"] = json!(provider);
            }
            if let Some(profile) = &entry.profile_id {
                // Full routing triple: omitting profileId means "no profile".
                extra["profileId"] = json!(profile);
            }
        } else if let Some(model_id) = &request.model_id {
            extra["modelId"] = json!(model_id);
            if let Some(provider) = &request.provider_id {
                extra["providerId"] = json!(provider);
            }
        }
        if let Some(servers) = &request.session_mcp_servers {
            extra["config"] = json!({"mcpServers": servers});
        }
        // Ephemeral hosts (--no-session-log) fix their permission
        // surface and reject any permissionProfile selection with
        // -32030; durable hosts accept the explicit profile.
        let permission_profile = if request.no_session_log {
            None
        } else {
            Some(permission_mode.permission_profile())
        };
        let started = if resume.is_some() {
            connection
                .session_resume(
                    &session_id,
                    permission_mode.approval_mode(),
                    permission_mode.permission_profile(),
                )
                .await
        } else {
            connection
                .session_start(
                    &session_id,
                    &request.workspace,
                    permission_mode.approval_mode(),
                    permission_profile,
                    extra,
                )
                .await
        };
        if let Err(err) = started {
            connection.shutdown().await;
            return Err(err).context("opening Muse session failed");
        }

        let agent_id = new_uuid_v7();
        let snapshot = AgentSnapshot {
            agent_id: agent_id.clone(),
            team_id: team.id.clone(),
            role: request.role,
            session_id: session_id.clone(),
            status: AgentStatus::Running,
            model_id: model_entry
                .as_ref()
                .map(|e| e.model_id.clone())
                .or_else(|| request.model_id.clone()),
            provider_id: model_entry
                .as_ref()
                .and_then(|e| e.provider_id.clone())
                .or_else(|| request.provider_id.clone())
                .or_else(|| provider_override.clone()),
            reasoning_effort: Some(effort.clone()),
            permission_mode,
            workspace: request.workspace.to_string_lossy().into_owned(),
            prompt: request.prompt.clone(),
            parent_agent_id: request.parent_agent_id.clone(),
            output: String::new(),
            reasoning: String::new(),
            tool_calls: Vec::new(),
            timeline: Vec::new(),
            input_tokens: None,
            output_tokens: None,
            total_tokens: None,
            context_used: None,
            initial_context_used: None,
            startup_bytes: Some(json!({
                "task":task_bytes, "schema_instruction":request.prompt.len()-task_bytes,
                "developer_prefix":request.developer_prefix.as_ref().map_or(0,String::len),
                "session_mcp_config":request.session_mcp_servers.as_ref().map_or(0,|v|v.to_string().len())
            })),
            context_window: None,
            error: None,
            result_summary: None,
            result: None,
            seq: 0,
            historical: false,
            created_at: now_rfc3339(),
            updated_at: now_rfc3339(),
            finished_at: None,
        };
        if !request.no_session_log && self.policy.get().is_some_and(|p| p.close_after_turn) {
            // Terminal history replaces this record. An abrupt restart leaves
            // the durable session ID available for explicit recovery.
            let mut checkpoint = snapshot.clone();
            checkpoint.status = AgentStatus::Failed;
            checkpoint.error = Some("Server interrupted before turn completion".into());
            self.history.append(&checkpoint);
        }
        let entry = Arc::new(AgentEntry {
            snapshot: Mutex::new(snapshot),
            connection: connection.clone(),
            turn_id: Mutex::new(None),
            item_kinds: Mutex::new(HashMap::new()),
            item_deltas: Mutex::new(HashSet::new()),
            seq: std::sync::atomic::AtomicU64::new(0),
            finished: AtomicBool::new(false),
            validator,
            close_after_turn: request.run_timeout.is_some()
                || self.policy.get().is_some_and(|p| p.close_after_turn),
        });
        self.agents.lock().insert(agent_id.clone(), entry.clone());
        slot.0 = None;

        self.spawn_pumps(entry.clone(), request.run_timeout);
        self.emit_agent(entry.snapshot());

        let (turn_id, _raw) = match connection
            .turn_start(
                &session_id,
                &request.prompt,
                Some(&effort),
                request.developer_prefix.as_deref(),
            )
            .await
        {
            Ok(pair) => pair,
            Err(err) => {
                self.agents.lock().remove(&agent_id);
                self.finish_entry(&entry);
                entry.update(|s| {
                    s.status = AgentStatus::Failed;
                    s.error = Some(err.to_string());
                });
                self.persist_history(&entry);
                connection.shutdown().await;
                return Err(err).context("turn/start failed");
            }
        };
        *entry.turn_id.lock() = Some(turn_id);
        let snap = entry.snapshot();
        self.emit_agent(snap.clone());
        Ok(snap)
    }

    fn spawn_pumps(&self, entry: Arc<AgentEntry>, run_timeout: Option<Duration>) {
        let (done, mut stopped) = tokio::sync::oneshot::channel::<()>();
        // Server requests -> approval queue.
        if let Some(mut rx) = entry.connection.take_server_requests() {
            let approvals = self.approvals.clone();
            let entry_clone = entry.clone();
            let events = self.events.clone();
            tokio::spawn(async move {
                while let Some(req) = tokio::select! {req=rx.recv()=>req,_=&mut stopped=>None} {
                    match req.method.as_str() {
                        "approval/request" => {
                            let item = approval_item_from_params(&entry_clone, &req.params);
                            entry_clone.update(|s| {
                                if matches!(s.status, AgentStatus::Running | AgentStatus::Starting)
                                {
                                    s.status = AgentStatus::WaitingApproval;
                                }
                            });
                            approvals.register_approval(item);
                            let _ = events.send(CoreEvent::agent_updated(entry_clone.snapshot()));
                        }
                        "userInput/request" => {
                            let item = user_input_item_from_params(&entry_clone, &req.params);
                            entry_clone.update(|s| {
                                if matches!(s.status, AgentStatus::Running | AgentStatus::Starting)
                                {
                                    s.status = AgentStatus::WaitingInput;
                                }
                            });
                            approvals.register_user_input(item);
                            let _ = events.send(CoreEvent::agent_updated(entry_clone.snapshot()));
                        }
                        other => {
                            tracing::warn!(
                                method = other,
                                "unexpected server request from muse host"
                            );
                        }
                    }
                }
            });
        }

        // Notifications -> snapshot streaming + terminal handling.
        let mut notify_rx = entry.connection.subscribe();
        let entry_clone = entry.clone();
        let events = self.events.clone();
        let approvals = self.approvals.clone();
        let active_count = self.active_count.clone();
        let history = self.history.clone();
        let close = entry.close_after_turn;
        tokio::spawn(async move {
            let deadline = async {
                match run_timeout {
                    Some(d) => tokio::time::sleep(d).await,
                    None => std::future::pending::<()>().await,
                }
            };
            tokio::pin!(deadline);
            loop {
                let note = match tokio::select! {
                    biased;
                    _ = &mut deadline => Ok(mct_msp::client::MspNotification {
                        method: "turn/completed".into(),
                        params: json!({"terminal":"failed","error":{"message":"run_timeout_secs exceeded"}}),
                    }),
                    next = notify_rx.recv() => next,
                } {
                    Ok(n) => n,
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        // AP-14: resync this agent with a full snapshot
                        // instead of silently dropping missed events.
                        let _ = events.send(CoreEvent::agent_updated(entry_clone.snapshot()));
                        continue;
                    }
                    Err(_) => break,
                };
                handle_notification(
                    &entry_clone,
                    &events,
                    &approvals,
                    &active_count,
                    &history,
                    &note.method,
                    &note.params,
                );
                if entry_clone.finished.load(Ordering::SeqCst)
                    && (close || entry_clone.connection.is_closed())
                {
                    let _ = done.send(());
                    entry_clone.connection.shutdown().await;
                    break;
                }
            }
        });
    }

    // -- queries --------------------------------------------------------------

    pub fn get_agent(&self, agent_id: &str) -> Option<AgentSnapshot> {
        let live = self.agents.lock().get(agent_id).map(|e| e.snapshot());
        live.or_else(|| self.history.get(agent_id))
    }

    pub fn agent_summaries(
        &self,
        team: Option<&str>,
        status: Option<&str>,
        include_output: Option<bool>,
    ) -> Vec<Value> {
        let output =
            include_output.unwrap_or_else(|| self.policy.get().is_some_and(|p| p.list_output));
        let mut rows = Vec::new();
        let mut collect = |s: &AgentSnapshot, historical: bool| {
            if team.is_some_and(|t| t != s.team_id)
                || status.is_some_and(|t| t != s.status.as_str())
            {
                return;
            }
            let mut row = json!({
                "role":s.role, "workspace":s.workspace,"model_id":s.model_id,
                "provider_id":s.provider_id, "reasoning_effort":s.reasoning_effort,
                "context_window":s.context_window, "total_tokens":s.total_tokens,
                "agent_id":s.agent_id, "team_id":s.team_id, "status":s.status.as_str(),
                "created_at":s.created_at, "updated_at":s.updated_at, "historical":historical,
                "initial_context_used":s.initial_context_used, "context_used":s.context_used,
                "prompt_bytes":s.prompt.len(), "startup_bytes":s.startup_bytes
            });
            if output {
                row["output"] = json!(s.output);
            }
            rows.push(row);
        };
        let agents = self.agents.lock();
        for entry in agents.values() {
            collect(&entry.snapshot.lock(), false);
        }
        self.history.visit(|s| {
            if !agents.contains_key(&s.agent_id) {
                collect(s, true)
            }
        });
        drop(agents);
        rows.sort_by(|a, b| b["created_at"].as_str().cmp(&a["created_at"].as_str()));

        rows
    }
    pub fn list_agents(&self, team_id: Option<&str>) -> Vec<AgentSnapshot> {
        let guard = self.agents.lock();
        let mut out: Vec<AgentSnapshot> = guard
            .values()
            .map(|e| e.snapshot())
            .filter(|s| team_id.map(|t| s.team_id == t).unwrap_or(true))
            .collect();
        let live_ids: std::collections::HashSet<String> =
            out.iter().map(|s| s.agent_id.clone()).collect();
        for mut snap in self.history.list() {
            if live_ids.contains(&snap.agent_id) {
                continue;
            }
            if !team_id.map(|t| snap.team_id == t).unwrap_or(true) {
                continue;
            }
            snap.historical = true;
            out.push(snap);
        }
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        out
    }

    fn entry(&self, agent_id: &str) -> Result<Arc<AgentEntry>> {
        self.agents
            .lock()
            .get(agent_id)
            .cloned()
            .with_context(|| format!("agent {agent_id} not found"))
    }

    fn entry_by_session(&self, session_id: &str) -> Option<Arc<AgentEntry>> {
        let guard = self.agents.lock();
        guard
            .values()
            .find(|e| e.snapshot().session_id == session_id)
            .cloned()
    }

    /// Wait until the agent reaches a terminal status or `timeout`
    /// elapses (returns the last snapshot either way).
    pub async fn wait_agent(&self, agent_id: &str, timeout: Duration) -> Result<AgentSnapshot> {
        let entry = self.entry(agent_id)?;
        let deadline = Instant::now() + timeout;
        loop {
            let snap = entry.snapshot();
            if snap.status.is_terminal() {
                return Ok(snap);
            }
            if Instant::now() >= deadline {
                anyhow::bail!(
                    "timeout waiting for agent {agent_id} (status: {})",
                    snap.status.as_str()
                );
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Wait for several agents; returns snapshots in request order.
    /// Times out with the last known states attached to the error.
    pub async fn wait_agents(
        &self,
        agent_ids: &[String],
        timeout: Duration,
    ) -> Result<Vec<AgentSnapshot>> {
        let deadline = Instant::now() + timeout;
        loop {
            let snaps: Vec<AgentSnapshot> = agent_ids
                .iter()
                .map(|id| {
                    self.get_agent(id)
                        .with_context(|| format!("agent {id} not found"))
                })
                .collect::<Result<Vec<_>>>()?;
            if snaps.iter().all(|s| s.status.is_terminal()) {
                return Ok(snaps);
            }
            if Instant::now() >= deadline {
                let pending: Vec<String> = snaps
                    .iter()
                    .filter(|s| !s.status.is_terminal())
                    .map(|s| s.agent_id.clone())
                    .collect();
                anyhow::bail!("timeout waiting for agents: {}", pending.join(", "));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    // -- steering / stopping ------------------------------------------------------

    pub async fn steer_agent(&self, agent_id: &str, message: &str) -> Result<AgentSnapshot> {
        let entry = self.entry(agent_id)?;
        let snap = entry.snapshot();
        anyhow::ensure!(
            !message.trim().is_empty(),
            "steer message must not be empty"
        );
        let session_id = snap.session_id.clone();
        if snap.status.is_terminal() {
            anyhow::ensure!(
                !entry.close_after_turn && !entry.connection.is_closed(),
                "agent session closed"
            );
            let mut slot = self.reserve_slot(self.settings().max_concurrent_agents)?;
            anyhow::ensure!(
                entry.finished.swap(false, Ordering::SeqCst),
                "agent is already running"
            );
            slot.0 = None;
            // Follow-up turn on the still-live connection.
            entry.update(|s| {
                s.status = AgentStatus::Running;
                s.error = None;
                s.finished_at = None;
            });

            let effort = snap.reasoning_effort.clone();
            match entry
                .connection
                .turn_start(&session_id, message, effort.as_deref(), None)
                .await
            {
                Ok((turn_id, _)) => {
                    *entry.turn_id.lock() = Some(turn_id);
                }
                Err(err) => {
                    entry.update(|s| {
                        s.status = AgentStatus::Failed;
                        s.error = Some(err.to_string());
                        s.finished_at = Some(now_rfc3339());
                    });
                    self.finish_entry(&entry);
                    return Err(err).context("follow-up turn/start failed");
                }
            }
        } else {
            let expected = entry.turn_id.lock().clone();
            let steered = match &expected {
                Some(turn_id) => entry
                    .connection
                    .turn_steer(&session_id, turn_id, message)
                    .await
                    .ok(),
                None => None,
            };
            if steered.is_none() {
                anyhow::ensure!(!entry.close_after_turn, "could not steer the current turn");
                // Turn may have ended between read and steer; queue a
                // fresh turn instead of losing the message.
                let effort = snap.reasoning_effort.clone();
                let (turn_id, _) = entry
                    .connection
                    .turn_start(&session_id, message, effort.as_deref(), None)
                    .await
                    .context("steer fallback turn/start failed")?;
                *entry.turn_id.lock() = Some(turn_id);
            }
        }
        let snap = entry.snapshot();
        self.emit_agent(snap.clone());
        Ok(snap)
    }

    pub async fn stop_agent(&self, agent_id: &str) -> Result<AgentSnapshot> {
        let entry = self.entry(agent_id)?;
        let snap = entry.snapshot();
        if !snap.status.is_terminal() {
            let turn_id = entry.turn_id.lock().clone();
            let _ = tokio::time::timeout(
                Duration::from_secs(3),
                entry
                    .connection
                    .turn_interrupt(&snap.session_id, turn_id.as_deref()),
            )
            .await;
        }
        if !entry.finished.swap(true, Ordering::SeqCst) {
            self.active_count.release();
            entry.update(|s| {
                s.status = AgentStatus::Stopped;
                s.finished_at = Some(now_rfc3339());
            });
            self.approvals.clear_agent(agent_id);
            self.persist_history(&entry);
        }
        entry.connection.shutdown().await;
        let snap = entry.snapshot();
        self.emit_agent(snap.clone());
        Ok(snap)
    }

    pub async fn shutdown_all(&self) {
        let ids: Vec<String> = self
            .agents
            .lock()
            .iter()
            .filter(|(_, e)| {
                !e.finished.load(Ordering::SeqCst) || !e.connection.shutdown_complete()
            })
            .map(|(id, _)| id.clone())
            .collect();
        futures_util::future::join_all(ids.iter().map(|id| self.stop_agent(id))).await;
    }

    fn finish_entry(&self, entry: &AgentEntry) {
        if !entry.finished.swap(true, Ordering::SeqCst) {
            self.active_count.release();
        }
    }

    fn persist_history(&self, entry: &AgentEntry) {
        self.history.append(&entry.snapshot());
    }

    /// Clear the persisted agent history (AP-14).
    pub fn clear_history(&self) {
        self.history.clear();
    }

    // -- approvals --------------------------------------------------------------

    pub async fn decide_approval(
        &self,
        approval_id: &str,
        choice_id: &str,
        feedback: Option<&str>,
    ) -> Result<ApprovalItem> {
        let item = self
            .approvals
            .take_approval(approval_id)
            .with_context(|| format!("approval {approval_id} not found or already decided"))?;
        if !item.choices.is_empty() && !item.choices.iter().any(|c| c.choice_id == choice_id) {
            // Put it back: the caller picked a choice the host never offered.
            self.approvals.register_approval(item.clone());
            anyhow::bail!(
                "choice '{choice_id}' is not one of the offered choices for approval {approval_id}"
            );
        }
        let entry = self
            .entry_by_session(&item.session_id)
            .with_context(|| format!("session {} not found", item.session_id))?;
        entry
            .connection
            .approval_decide(
                &item.session_id,
                approval_id,
                &item.requirement_id,
                choice_id,
                feedback,
            )
            .await
            .context("approval/decide failed")?;
        entry.update(|s| {
            if s.status == AgentStatus::WaitingApproval {
                s.status = AgentStatus::Running;
            }
        });
        self.emit_agent(entry.snapshot());
        Ok(item)
    }

    /// Convenience: decide with the least-privilege allow/deny choice.
    pub async fn decide_approval_auto(
        &self,
        approval_id: &str,
        allow: bool,
        feedback: Option<&str>,
    ) -> Result<ApprovalItem> {
        let pending = self.approvals.pending_approvals();
        let item = pending
            .iter()
            .find(|i| i.id == approval_id)
            .with_context(|| format!("approval {approval_id} not found"))?;
        let choice_id = crate::models::pick_choice(&item.choices, allow)
            .with_context(|| "no suitable choice offered for this approval")?;
        self.decide_approval(approval_id, &choice_id, feedback)
            .await
    }

    pub async fn answer_user_input(
        &self,
        user_input_id: &str,
        answers: Value,
    ) -> Result<UserInputItem> {
        let arr = answers
            .as_array()
            .context("answers must be an array")?
            .clone();
        anyhow::ensure!(!arr.is_empty(), "answers must not be empty");
        for answer in &arr {
            if let Some(text) = answer.get("freeText").and_then(Value::as_str) {
                anyhow::ensure!(
                    text.chars().count() <= 500,
                    "freeText answers are limited to 500 characters"
                );
            }
            if let Some(text) = answer.get("note").and_then(Value::as_str) {
                anyhow::ensure!(
                    text.chars().count() <= 500,
                    "notes are limited to 500 characters"
                );
            }
        }
        let item = self
            .approvals
            .take_user_input(user_input_id)
            .with_context(|| format!("user input {user_input_id} not found or already answered"))?;
        let entry = self
            .entry_by_session(&item.session_id)
            .with_context(|| format!("session {} not found", item.session_id))?;
        entry
            .connection
            .user_input_answer(&item.session_id, user_input_id, Value::Array(arr))
            .await
            .context("userInput/answer failed")?;
        entry.update(|s| {
            if s.status == AgentStatus::WaitingInput {
                s.status = AgentStatus::Running;
            }
        });
        self.emit_agent(entry.snapshot());
        Ok(item)
    }
}

// ---------------------------------------------------------------------------
// Notification handling (pure helpers + pump glue)
// ---------------------------------------------------------------------------

fn handle_notification(
    entry: &AgentEntry,
    events: &broadcast::Sender<CoreEvent>,
    approvals: &ApprovalQueue,
    active_count: &Slots,
    history: &HistoryStore,
    method: &str,
    params: &Value,
) {
    match method {
        "item/started" | "item/updated" => {
            if let Some(item) = params.get("item") {
                remember_item(entry, params, item);
                record_tool_call(entry, item);
            }
            let _ = events.send(CoreEvent::agent_updated(entry.snapshot()));
        }
        "item/delta" => {
            if let (Some(item_id), Some(delta)) = (
                params.get("itemId").and_then(Value::as_str),
                params.get("delta").and_then(Value::as_str),
            ) {
                entry.item_deltas.lock().insert(item_id.to_string());
                let kind = entry
                    .item_kinds
                    .lock()
                    .get(item_id)
                    .cloned()
                    .unwrap_or_default();
                let field = params
                    .get("field")
                    .and_then(Value::as_str)
                    .unwrap_or("text");
                let reasoning_field = field.starts_with("summary") || is_reasoning_kind(&kind);
                let status = {
                    // Clone the snapshot fields we need under the lock
                    // via update's closure return through a cell.
                    let mut status = AgentStatus::Running;
                    entry.update(|s| {
                        let is_reasoning = reasoning_field && field != "output";
                        if is_reasoning {
                            s.append_reasoning(delta);
                        } else {
                            s.append_output(delta);
                        }
                        timeline_upsert(
                            &mut s.timeline,
                            item_id,
                            if is_reasoning { "reasoning" } else { "output" },
                            Some(delta),
                            None,
                            None,
                            None,
                        );
                        if matches!(s.status, AgentStatus::Starting) {
                            s.status = AgentStatus::Running;
                        }
                        status = s.status;
                    });
                    status
                };
                let seq = entry.next_seq();
                let (output_append, reasoning_append) = if reasoning_field && field != "output" {
                    (None, Some(delta.to_string()))
                } else {
                    (Some(delta.to_string()), None)
                };
                let agent_id = entry.snapshot().agent_id;
                let _ = events.send(CoreEvent::agent_delta(AgentDelta {
                    agent_id,
                    item_id: Some(item_id.to_string()),
                    output_append,
                    reasoning_append,
                    status: Some(status),
                    seq_from: seq,
                    seq,
                }));
            }
        }
        "item/completed" => {
            if let Some(item) = params.get("item") {
                remember_item(entry, params, item);
                record_tool_call(entry, item);
                // Append final text only when nothing was streamed for
                // this item (deltas + completed text would duplicate).
                let item_id = params.get("item").and_then(item_id_of).or_else(|| {
                    params
                        .get("itemId")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                });
                let streamed = item_id
                    .as_ref()
                    .map(|id| entry.item_deltas.lock().contains(id))
                    .unwrap_or(false);
                if !streamed {
                    let kind = item_kind_of(item).unwrap_or_default();
                    let timeline_id = item_id.clone().unwrap_or_default();
                    for (field, text) in item_text_parts(item) {
                        let item_kind = if field == "output" || !is_reasoning_kind(&kind) {
                            "output"
                        } else {
                            "reasoning"
                        };
                        let tid = timeline_id.clone();
                        entry.update(|s| {
                            if item_kind == "output" {
                                s.append_output(&text);
                            } else {
                                s.append_reasoning(&text);
                            }
                            if !tid.is_empty() {
                                timeline_upsert(
                                    &mut s.timeline,
                                    &tid,
                                    item_kind,
                                    Some(&text),
                                    None,
                                    None,
                                    None,
                                );
                            }
                        });
                    }
                }
            }
            let _ = events.send(CoreEvent::agent_updated(entry.snapshot()));
        }
        "session/tokenUsage" => {
            let (input, output, total) = extract_token_usage(params);
            entry.update(|s| {
                if input.is_some() {
                    s.input_tokens = input;
                }
                if output.is_some() {
                    s.output_tokens = output;
                }
                if total.is_some() {
                    s.total_tokens = total;
                }
            });
            let _ = events.send(CoreEvent::agent_updated(entry.snapshot()));
        }
        "session/contextUsage" => {
            let used = params.get("usedTokens").and_then(Value::as_i64);
            let window = params.get("windowTokens").and_then(Value::as_i64);
            entry.update(|s| {
                if used.is_some() {
                    s.initial_context_used = s.initial_context_used.or(used);
                    s.context_used = used;
                }
                if window.is_some() {
                    s.context_window = window;
                }
            });
            let _ = events.send(CoreEvent::agent_updated(entry.snapshot()));
        }
        "approval/resolved" => {
            if let Some(id) = params.get("approvalId").and_then(Value::as_str) {
                approvals.register_resolved_approval(id);
            }
            entry.update(|s| {
                if s.status == AgentStatus::WaitingApproval {
                    s.status = AgentStatus::Running;
                }
            });
            let _ = events.send(CoreEvent::agent_updated(entry.snapshot()));
        }
        "userInput/settled" => {
            if let Some(id) = params.get("userInputId").and_then(Value::as_str) {
                approvals.take_user_input(id);
            }
            entry.update(|s| {
                if s.status == AgentStatus::WaitingInput {
                    s.status = AgentStatus::Running;
                }
            });
            let _ = events.send(CoreEvent::agent_updated(entry.snapshot()));
        }
        "turn/completed" | "mct/hostExited" => {
            if entry.finished.swap(true, Ordering::SeqCst) {
                return;
            }
            approvals.clear_agent(&entry.snapshot.lock().agent_id);
            let exit = json!({"terminal":"failed","error":{"message":"Muse host exited before completion"}});
            let params = if method == "mct/hostExited" {
                &exit
            } else {
                params
            };
            let terminal = params
                .get("terminal")
                .and_then(Value::as_str)
                .unwrap_or("completed")
                .to_string();
            let error_text = params
                .get("error")
                .and_then(|e| e.get("message").or_else(|| e.get("reason")))
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    params
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                });
            let usage = params.get("usage").cloned();
            if let Some(usage) = &usage {
                let (input, output, total) = extract_token_usage(&json!({"usage": usage}));
                entry.update(|s| {
                    if input.is_some() {
                        s.input_tokens = input;
                    }
                    if output.is_some() {
                        s.output_tokens = output;
                    }
                    if total.is_some() {
                        s.total_tokens = total;
                    }
                });
            }
            let already_stopped = entry.snapshot().status == AgentStatus::Stopped;
            entry.update(|s| {
                if !already_stopped {
                    match terminal.as_str() {
                        "completed" => {
                            s.status = AgentStatus::Completed;
                            if let Some(v) = &entry.validator {
                                s.result = serde_json::from_str::<Value>(s.output.trim())
                                    .ok()
                                    .filter(|r| v.is_valid(r));
                                if s.result.is_none() {
                                    s.status = AgentStatus::Failed;
                                    s.error = Some("Output does not match result_schema".into());
                                }
                            }
                            let tail = tail_text(&s.output, 2000);
                            if !tail.trim().is_empty() {
                                s.result_summary = Some(tail);
                            }
                        }
                        "cancelled" => {
                            s.status = AgentStatus::Stopped;
                        }
                        _ => {
                            s.status = AgentStatus::Failed;
                            s.error = Some(error_text.clone().unwrap_or_else(|| {
                                format!("turn ended with terminal '{terminal}'")
                            }));
                        }
                    }
                }
                s.finished_at = Some(now_rfc3339());
            });
            active_count.release();
            history.append(&entry.snapshot());
            let _ = events.send(CoreEvent::agent_updated(entry.snapshot()));
        }
        _ => {}
    }
}

const MAX_TIMELINE_ITEMS: usize = 500;
const MAX_TIMELINE_ITEM_BYTES: usize = 64 * 1024;

fn timeline_kind_of(kind: &str) -> &'static str {
    if is_reasoning_kind(kind) {
        "reasoning"
    } else if kind.to_ascii_lowercase().contains("tool") {
        "tool"
    } else {
        "output"
    }
}

fn cap_front(text: &mut String, max_bytes: usize) {
    if text.len() > max_bytes {
        let mut cut = text.len() - max_bytes;
        while cut < text.len() && !text.is_char_boundary(cut) {
            cut += 1;
        }
        text.drain(..cut);
    }
}

/// Insert or update one timeline entry; appended text keeps the
/// existing position (chronology = first-seen order, AP-11).
#[allow(clippy::too_many_arguments)]
fn timeline_upsert(
    timeline: &mut Vec<TimelineItem>,
    id: &str,
    kind: &str,
    append: Option<&str>,
    status: Option<String>,
    name: Option<String>,
    summary: Option<String>,
) {
    if let Some(existing) = timeline.iter_mut().find(|i| i.id == id) {
        if let Some(text) = append {
            existing.text.push_str(text);
            cap_front(&mut existing.text, MAX_TIMELINE_ITEM_BYTES);
        }
        if status.is_some() {
            existing.status = status;
        }
        if name.is_some() {
            existing.name = name;
        }
        if summary.is_some() {
            existing.summary = summary;
        }
        return;
    }
    let mut text = append.unwrap_or_default().to_string();
    cap_front(&mut text, MAX_TIMELINE_ITEM_BYTES);
    timeline.push(TimelineItem {
        id: id.to_string(),
        kind: kind.to_string(),
        text,
        status,
        name,
        summary,
        at: now_rfc3339(),
    });
    if timeline.len() > MAX_TIMELINE_ITEMS {
        let excess = timeline.len() - MAX_TIMELINE_ITEMS;
        timeline.drain(..excess);
    }
}

fn is_reasoning_kind(kind: &str) -> bool {
    let lower = kind.to_ascii_lowercase();
    lower.contains("reason") || lower.contains("thought") || lower.contains("thinking")
}

fn item_id_of(item: &Value) -> Option<String> {
    item.get("itemId")
        .or_else(|| item.get("id"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn item_kind_of(item: &Value) -> Option<String> {
    item.get("kind")
        .or_else(|| item.get("type"))
        .or_else(|| item.get("itemKind"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn remember_item(entry: &AgentEntry, params: &Value, item: &Value) {
    let id = item_id_of(item).or_else(|| {
        params
            .get("itemId")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let kind = item_kind_of(item);
    if let (Some(id), Some(kind)) = (id, kind) {
        let status = item
            .get("status")
            .or_else(|| item.get("state"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let name = item
            .get("toolName")
            .or_else(|| item.get("name"))
            .or_else(|| item.get("tool").and_then(|t| t.get("name")))
            .and_then(Value::as_str)
            .map(str::to_string);
        let timeline_kind = timeline_kind_of(&kind).to_string();
        entry.item_kinds.lock().insert(id.clone(), kind);
        entry.update(|s| {
            timeline_upsert(
                &mut s.timeline,
                &id,
                &timeline_kind,
                None,
                status,
                name,
                None,
            );
        });
    }
}

fn record_tool_call(entry: &AgentEntry, item: &Value) {
    let kind = item_kind_of(item).unwrap_or_default();
    if !kind.to_ascii_lowercase().contains("tool") {
        return;
    }
    let Some(item_id) = item_id_of(item) else {
        return;
    };
    let name = item
        .get("toolName")
        .or_else(|| item.get("name"))
        .or_else(|| item.get("tool").and_then(|t| t.get("name")))
        .and_then(Value::as_str)
        .map(str::to_string);
    let status = item
        .get("status")
        .or_else(|| item.get("state"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let summary = item
        .get("commandText")
        .or_else(|| item.get("command"))
        .or_else(|| item.get("summary"))
        .and_then(Value::as_str)
        .map(|s| truncate_text(s, 300));
    entry.update(|s| {
        if let Some(existing) = s.tool_calls.iter_mut().find(|t| t.item_id == item_id) {
            if name.is_some() {
                existing.name = name.clone();
            }
            if status.is_some() {
                existing.status = status.clone();
            }
            if summary.is_some() {
                existing.summary = summary.clone();
            }
        } else {
            s.tool_calls.push(ToolCallRecord {
                item_id: item_id.clone(),
                name: name.clone(),
                status: status.clone(),
                summary: summary.clone(),
            });
        }
        if s.tool_calls.len() > 200 {
            let excess = s.tool_calls.len() - 200;
            s.tool_calls.drain(..excess);
        }
        timeline_upsert(
            &mut s.timeline,
            &item_id,
            "tool",
            None,
            status.clone(),
            name.clone(),
            summary.clone(),
        );
    });
}

/// (field, text) pairs worth appending from a completed item.
fn item_text_parts(item: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(text) = item.get("text").and_then(Value::as_str) {
        out.push(("text".to_string(), text.to_string()));
    }
    if let Some(text) = item.get("output").and_then(Value::as_str) {
        out.push(("output".to_string(), text.to_string()));
    }
    if let Some(summary) = item.get("summary") {
        match summary {
            Value::String(s) => out.push(("summary.0".to_string(), s.clone())),
            Value::Array(parts) => {
                for (i, part) in parts.iter().enumerate() {
                    if let Some(s) = part.as_str() {
                        out.push((format!("summary.{i}"), s.to_string()));
                    } else if let Some(s) = part.get("text").and_then(Value::as_str) {
                        out.push((format!("summary.{i}"), s.to_string()));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn extract_token_usage(params: &Value) -> (Option<i64>, Option<i64>, Option<i64>) {
    let get = |obj: &Value, keys: &[&str]| -> Option<i64> {
        keys.iter()
            .find_map(|k| obj.get(*k).and_then(Value::as_i64))
    };
    if let Some(cum) = params.get("cumulative") {
        let input = get(cum, &["inputTokens", "promptTokens"]);
        let output = get(cum, &["outputTokens"]);
        let total = get(cum, &["totalTokens"]).or(match (input, output) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        });
        return (input, output, total);
    }
    if let Some(usage) = params.get("usage") {
        // Merge: usage block wins per-field, top-level counters fill gaps.
        let input = get(usage, &["inputTokens", "promptTokens"])
            .or_else(|| params.get("promptTokens").and_then(Value::as_i64))
            .or_else(|| params.get("inputTokens").and_then(Value::as_i64));
        let output = get(usage, &["outputTokens"])
            .or_else(|| params.get("outputTokens").and_then(Value::as_i64));
        let total = get(usage, &["totalTokens"])
            .or_else(|| params.get("totalTokens").and_then(Value::as_i64))
            .or(match (input, output) {
                (Some(a), Some(b)) => Some(a + b),
                _ => None,
            });
        return (input, output, total);
    }
    let input = params
        .get("promptTokens")
        .and_then(Value::as_i64)
        .or_else(|| params.get("inputTokens").and_then(Value::as_i64));
    let output = params.get("outputTokens").and_then(Value::as_i64);
    let total = params
        .get("totalTokens")
        .and_then(Value::as_i64)
        .or(match (input, output) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        });
    (input, output, total)
}

fn tail_text(text: &str, max_chars: usize) -> String {
    let char_count = text.chars().count();
    if char_count <= max_chars {
        return text.to_string();
    }
    text.chars().skip(char_count - max_chars).collect()
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn approval_item_from_params(entry: &AgentEntry, params: &Value) -> ApprovalItem {
    let snap = entry.snapshot();
    let choices = params
        .get("availableChoices")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|c| ApprovalChoiceView {
                    choice_id: c
                        .get("choiceId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    label: c
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    decision: c
                        .get("decision")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    scope: c.get("scope").and_then(Value::as_str).map(str::to_string),
                    accepts_feedback: c
                        .get("acceptsFeedback")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default();
    let subject_summary = params
        .get("subject")
        .map(|s| truncate_text(&s.to_string(), 500))
        .or_else(|| {
            params
                .get("rawArgs")
                .and_then(Value::as_str)
                .map(|s| truncate_text(s, 500))
        })
        .or_else(|| {
            params
                .get("toolName")
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    ApprovalItem {
        id: params
            .get("approvalId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        agent_id: snap.agent_id,
        session_id: params
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap_or(&snap.session_id)
            .to_string(),
        requirement_id: params
            .get("currentRequirementId")
            .cloned()
            .unwrap_or(Value::Null),
        choices,
        status: ApprovalStatus::Pending,
        tool_name: params
            .get("toolName")
            .and_then(Value::as_str)
            .map(str::to_string),
        subject_summary,
        reviewer_reason: params
            .get("reviewerReason")
            .and_then(Value::as_str)
            .map(str::to_string),
        raw_params: Some(params.clone()),
        created_at: now_rfc3339(),
    }
}

fn user_input_item_from_params(entry: &AgentEntry, params: &Value) -> UserInputItem {
    let snap = entry.snapshot();
    UserInputItem {
        id: params
            .get("userInputId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        agent_id: snap.agent_id,
        session_id: params
            .get("sessionId")
            .and_then(Value::as_str)
            .unwrap_or(&snap.session_id)
            .to_string(),
        questions: params.get("questions").cloned().unwrap_or(json!([])),
        status: ApprovalStatus::Pending,
        created_at: now_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_is_reserved_before_start_and_released_on_drop() {
        let (manager, _, _) = crate::build_core(Default::default());
        let slot = manager.reserve_slot(1).unwrap();
        assert!(matches!(
            manager
                .reserve_slot(1)
                .err()
                .unwrap()
                .downcast_ref::<SpawnError>(),
            Some(SpawnError::Capacity(1, 1))
        ));
        drop(slot);
        assert_eq!(manager.active_count(), 0);
    }

    #[test]
    fn token_usage_extraction_shapes() {
        let (i, o, t) = extract_token_usage(&json!({
            "cumulative": {"inputTokens": 100, "outputTokens": 25, "totalTokens": 125}
        }));
        assert_eq!((i, o, t), (Some(100), Some(25), Some(125)));
        let (i, o, t) = extract_token_usage(&json!({
            "promptTokens": 10, "totalTokens": 14, "usage": {"outputTokens": 4}
        }));
        assert_eq!(i, Some(10));
        assert_eq!(o, Some(4));
        assert_eq!(t, Some(14));
    }

    #[test]
    fn timeline_upsert_appends_in_place_and_caps() {
        let mut timeline: Vec<TimelineItem> = Vec::new();
        timeline_upsert(&mut timeline, "a", "output", Some("hel"), None, None, None);
        timeline_upsert(
            &mut timeline,
            "b",
            "tool",
            None,
            Some("running".into()),
            Some("shell".into()),
            None,
        );
        timeline_upsert(&mut timeline, "a", "output", Some("lo"), None, None, None);
        assert_eq!(timeline.len(), 2);
        assert_eq!(timeline[0].id, "a");
        assert_eq!(timeline[0].text, "hello");
        assert_eq!(timeline[1].kind, "tool");
        for i in 0..600 {
            timeline_upsert(
                &mut timeline,
                &format!("item-{i}"),
                "output",
                None,
                None,
                None,
                None,
            );
        }
        assert_eq!(timeline.len(), MAX_TIMELINE_ITEMS);
    }

    #[test]
    fn item_text_parts_collects_fields() {
        let parts = item_text_parts(&json!({
            "text": "hello", "summary": ["think", "more"]
        }));
        assert_eq!(parts.len(), 3);
        assert!(is_reasoning_kind("reasoning"));
        assert!(!is_reasoning_kind("toolCall"));
    }
}
