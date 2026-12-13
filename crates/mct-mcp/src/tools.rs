//! MCP tool implementations, dispatched against `TeamManager` /
//! `OrchestratorService` with scope enforcement.

use crate::protocol::Scope;
use anyhow::{Context, Result};
use mct_core::manager::{SpawnAgentRequest, TeamManager};
use mct_core::models::{AgentRole, AuditEntry, PermissionMode};
use mct_core::orchestrator::{DelegateRequest, OrchestratorService};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct ToolContext {
    pub manager: std::sync::Arc<TeamManager>,
    pub orchestrator: std::sync::Arc<OrchestratorService>,
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn arg_bool(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn arg_u64(args: &Value, key: &str, default: u64) -> u64 {
    args.get(key).and_then(Value::as_u64).unwrap_or(default)
}

fn parse_permission(args: &Value) -> Result<Option<PermissionMode>> {
    match arg_str(args, "permission_mode") {
        Some(raw) => PermissionMode::parse(raw).map(Some).ok_or_else(|| {
            anyhow::anyhow!(
                "invalid permission_mode '{raw}'; valid values: full-access, auto, supervised"
            )
        }),
        None => Ok(None),
    }
}

fn workspace_arg(args: &Value, fallback: &Path) -> Result<PathBuf> {
    let raw = arg_str(args, "workspace").unwrap_or("");
    let path = if raw.is_empty() {
        fallback.to_path_buf()
    } else {
        PathBuf::from(raw)
    };
    let abs = if path.is_absolute() {
        path
    } else {
        std::env::current_dir()?.join(path)
    };
    anyhow::ensure!(
        abs.is_dir(),
        "workspace does not exist or is not a directory: {}",
        abs.display()
    );
    Ok(abs)
}

fn canonical_or_self(path: &Path) -> PathBuf {
    // Canonicalize the longest existing ancestor and re-append the
    // remainder, so not-yet-existing children compare consistently.
    let mut current: &Path = path;
    let mut remainder: Vec<std::ffi::OsString> = Vec::new();
    loop {
        match std::fs::canonicalize(current) {
            Ok(canon) => {
                let mut out = canon;
                for part in remainder.iter().rev() {
                    out.push(part);
                }
                return out;
            }
            Err(_) => {
                let Some(name) = current.file_name() else {
                    return path.to_path_buf();
                };
                remainder.push(name.to_os_string());
                let Some(parent) = current.parent() else {
                    return path.to_path_buf();
                };
                current = parent;
            }
        }
    }
}

fn is_within(parent: &Path, child: &Path) -> bool {
    let parent = canonical_or_self(parent);
    let child = canonical_or_self(child);
    child.starts_with(&parent)
}

fn snapshot_json(snap: &mct_core::models::AgentSnapshot) -> Value {
    serde_json::to_value(snap).unwrap_or_else(|_| json!({"agent_id": snap.agent_id}))
}

#[allow(clippy::too_many_arguments)]
fn audit(
    ctx: &ToolContext,
    scope: &Scope,
    tool: &str,
    started: Instant,
    agent_id: Option<String>,
    team_id: Option<String>,
    success: bool,
    message: Option<String>,
) {
    ctx.manager.audit.record(AuditEntry {
        id: String::new(),
        at: String::new(),
        source: scope.audit_source().to_string(),
        tool: tool.to_string(),
        agent_id,
        team_id,
        duration_ms: Some(started.elapsed().as_millis() as i64),
        success,
        message,
    });
}

/// Execute a tool call. Returns `Ok(tool_result)` for both success and
/// tool-level execution errors (encoded as `isError` by callers via
/// `tool_err` wrapping happens here): the `Err` channel is reserved
/// for protocol violations (unknown tool / scope denial) that must
/// surface as JSON-RPC errors.
pub async fn dispatch_tool(
    ctx: &ToolContext,
    scope: &Scope,
    name: &str,
    args: &Value,
) -> Result<Value, ToolProtocolError> {
    let started = Instant::now();
    let known = [
        "mct_list_models",
        "mct_create_team",
        "mct_spawn_agent",
        "mct_get_agent_status",
        "mct_wait_agents",
        "mct_wait_any",
        "mct_steer_agent",
        "mct_stop_agent",
        "mct_list_agents",
        "mct_delegate_orchestration",
        "mct_complete_orchestration",
    ];
    if !known.contains(&name) {
        return Err(ToolProtocolError {
            code: -32602,
            message: format!("unknown tool: {name}"),
        });
    }
    if !scope.allows(name) {
        let message = match scope {
            Scope::Orchestrator { .. } if name == "mct_delegate_orchestration" => {
                "mct_delegate_orchestration is not available in the delegated orchestrator scope (recursion guard)".to_string()
            }
            Scope::External if name == "mct_complete_orchestration" => {
                "mct_complete_orchestration is only available to a delegated Muse orchestrator".to_string()
            }
            _ => format!("tool {name} is not available in this scope"),
        };
        return Err(ToolProtocolError {
            code: -32602,
            message,
        });
    }

    let outcome: Result<Value> = execute(ctx, scope, name, args).await;
    match outcome {
        Ok(value) => {
            // Flag full-access spawns in the activity log (AP-09).
            let flag_message = if matches!(name, "mct_spawn_agent" | "mct_delegate_orchestration")
                && arg_str(args, "permission_mode") == Some("full-access")
            {
                Some("full-access".to_string())
            } else {
                None
            };
            audit(
                ctx,
                scope,
                name,
                started,
                value
                    .get("agent_id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                value
                    .get("team_id")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                true,
                flag_message,
            );
            Ok(crate::protocol::tool_ok(&value))
        }
        Err(err) => {
            audit(
                ctx,
                scope,
                name,
                started,
                None,
                None,
                false,
                Some(format!("{err:#}")),
            );
            use mct_core::manager::SpawnError;
            let mut response = crate::protocol::tool_err(&format!("{err:#}"));
            response["structuredContent"] = match err.downcast_ref::<SpawnError>() {
                Some(SpawnError::UnknownTeam(id)) => json!({"code":"team_not_found","team_id":id}),
                Some(SpawnError::Capacity(n, max)) => {
                    json!({"code":"concurrency_limit","active":n,"limit":max})
                }
                Some(SpawnError::Rejected) => json!({"code":"model_rejected"}),
                Some(SpawnError::OutsideWorkspace) => json!({"code":"workspace_rejected"}),
                Some(SpawnError::QueueTimeout) => json!({"code":"queue_timeout"}),
                Some(SpawnError::Draining) => json!({"code":"draining"}),
                None => json!({"code":"tool_error"}),
            };
            Ok(response)
        }
    }
}

#[derive(Debug)]
pub struct ToolProtocolError {
    pub code: i64,
    pub message: String,
}

impl std::fmt::Display for ToolProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (code {})", self.message, self.code)
    }
}

async fn execute(ctx: &ToolContext, scope: &Scope, name: &str, args: &Value) -> Result<Value> {
    let manager = &ctx.manager;
    match name {
        "mct_list_models" => {
            let models = manager
                .list_models(false)
                .await
                .context("failed to load model catalog")?;
            Ok(json!({
                "models": models.iter().map(|m| json!({
                    "modelId": m.model_id,
                    "displayLabel": m.display_label,
                    "providerId": m.provider_id,
                    "profileId": m.profile_id,
                    "contextLimit": m.context_limit,
                    "outputLimit": m.output_limit,
                    "isDefault": m.is_default,
                    "description": m.description,
                    "reasoningEfforts": m.supported_efforts(),
                    "defaultReasoningEffort": m.default_reasoning_effort,
                })).collect::<Vec<_>>(),
            }))
        }
        "mct_create_team" => {
            if matches!(scope, Scope::Orchestrator { .. }) {
                anyhow::bail!("creating teams is not available in the delegated orchestrator scope; use your assigned team");
            }
            let workspace = workspace_arg(args, &std::env::current_dir()?)?;
            let team = manager.create_team(
                arg_str(args, "name").map(str::to_string),
                arg_str(args, "goal").map(str::to_string),
                workspace,
                parse_permission(args)?,
            )?;
            Ok(serde_json::to_value(team)?)
        }
        "mct_spawn_agent" => spawn_agent_tool(ctx, scope, args).await,
        "mct_get_agent_status" => {
            let agent_id = arg_str(args, "agent_id").context("agent_id is required")?;
            let snap = manager
                .get_agent(agent_id)
                .with_context(|| format!("agent {agent_id} not found"))?;
            enforce_team_scope(scope, &snap.team_id)?;
            Ok(snapshot_json(&snap))
        }
        "mct_wait_agents" => {
            let ids: Vec<String> = args
                .get("agent_ids")
                .and_then(Value::as_array)
                .context("agent_ids must be an array of strings")?
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            anyhow::ensure!(!ids.is_empty(), "agent_ids must not be empty");
            for id in &ids {
                let snap = manager
                    .get_agent(id)
                    .with_context(|| format!("agent {id} not found"))?;
                enforce_team_scope(scope, &snap.team_id)?;
            }
            let timeout = Duration::from_secs(arg_u64(args, "timeout_secs", 600).clamp(1, 3600));
            let snaps = manager.wait_agents(&ids, timeout).await?;
            Ok(json!({"agents": snaps.iter().map(snapshot_json).collect::<Vec<_>>() }))
        }
        "mct_steer_agent" => {
            let agent_id = arg_str(args, "agent_id").context("agent_id is required")?;
            let message = arg_str(args, "message").context("message is required")?;
            let existing = manager
                .get_agent(agent_id)
                .with_context(|| format!("agent {agent_id} not found"))?;
            enforce_team_scope(scope, &existing.team_id)?;
            let snap = manager.steer_agent(agent_id, message).await?;
            Ok(snapshot_json(&snap))
        }
        "mct_stop_agent" => {
            let agent_id = arg_str(args, "agent_id").context("agent_id is required")?;
            let existing = manager
                .get_agent(agent_id)
                .with_context(|| format!("agent {agent_id} not found"))?;
            enforce_team_scope(scope, &existing.team_id)?;
            let snap = manager.stop_agent(agent_id).await?;
            Ok(snapshot_json(&snap))
        }
        "mct_wait_any" => {
            let team = match scope {
                Scope::Orchestrator { team_id, .. } => Some(team_id.as_str()),
                Scope::External => arg_str(args, "team_id"),
            };
            let mut rx = manager.subscribe();
            let wait = async {
                loop {
                    let event = match rx.recv().await {
                        Ok(event) => event,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                            return json!({"resync":true})
                        }
                        Err(_) => return json!({"closed":true}),
                    };
                    if let Some(s) = event.agent {
                        if s.status.is_terminal() && team.is_none_or(|t| t == s.team_id) {
                            return json!({"agent_id":s.agent_id,"team_id":s.team_id,"status":s.status.as_str()});
                        }
                    }
                }
            };
            Ok(tokio::time::timeout(
                Duration::from_secs(arg_u64(args, "timeout_secs", 60).clamp(1, 3600)),
                wait,
            )
            .await
            .unwrap_or_else(|_| json!({"timed_out":true})))
        }
        "mct_list_agents" => {
            let team_filter = match scope {
                Scope::Orchestrator { team_id, .. } => Some(team_id.as_str()),
                Scope::External => arg_str(args, "team_id"),
            };
            let teams: Vec<_> = manager
                .list_teams()
                .into_iter()
                .filter(|t| team_filter.is_none_or(|id| id == t.id))
                .collect();
            let time = |key: &str| -> Result<Option<String>> {
                args.get(key)
                    .map(|raw| {
                        let parsed = chrono::DateTime::parse_from_rfc3339(
                            raw.as_str().context("expected RFC3339 timestamp")?,
                        )?;
                        Ok(parsed
                            .to_utc()
                            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
                    })
                    .transpose()
            };
            let since = time("since")?;
            let until = time("until")?;
            let mut rows = manager.agent_summaries(
                team_filter,
                arg_str(args, "status"),
                args.get("fields")
                    .and_then(Value::as_array)
                    .map(|keys| keys.iter().any(|v| v == "output")),
            );
            rows.retain(|row| {
                let updated = row["updated_at"].as_str().unwrap_or_default();
                since.as_deref().is_none_or(|v| updated >= v)
                    && until.as_deref().is_none_or(|v| updated < v)
            });
            rows.truncate(arg_u64(args, "limit", 100).clamp(1, 1000) as usize);
            if let Some(fields) = args.get("fields") {
                let keys = fields.as_array().context("fields must be an array")?;
                anyhow::ensure!(
                    !keys.is_empty() && keys.iter().all(Value::is_string),
                    "expected non-empty field names"
                );
                for row in &mut rows {
                    if let Some(obj) = row.as_object_mut() {
                        obj.retain(|key, _| keys.iter().any(|k| k == key.as_str()));
                    }
                }
            }
            let mut data = json!({"teams":teams,"agents":rows});
            if matches!(scope, Scope::External) {
                data["active"] = json!(manager.active_count());
                data["limit"] = json!(manager.settings().max_concurrent_agents);
                data["serve_processes"] = json!(manager.serve_count());
            }
            Ok(data)
        }
        "mct_delegate_orchestration" => {
            let goal = arg_str(args, "goal")
                .context("goal is required")?
                .to_string();
            let workspace = workspace_arg(args, &std::env::current_dir()?)?;
            if let Some(steps) = args.get("steps") {
                let steps = steps.as_array().context("steps must be an array")?;
                anyhow::ensure!(
                    (1..=32).contains(&steps.len())
                        && steps
                            .iter()
                            .all(|s| s.as_str().is_some_and(|p| !p.trim().is_empty())),
                    "expected 1 to 32 non-empty step prompts"
                );
                anyhow::ensure!(
                    arg_bool(args, "wait", true),
                    "deterministic pipelines require wait=true"
                );
                let team = manager.create_team(
                    arg_str(args, "name").map(String::from),
                    Some(goal.clone()),
                    workspace.clone(),
                    parse_permission(args)?,
                )?;
                let mut workers = Vec::new();
                let mut success = true;
                for step in steps {
                    let mut worker = json!({
                        "prompt":format!("{}\n{}",goal,step.as_str().unwrap()),
                        "team_id":team.id,"workspace":workspace,"queue":true,"wait":true,
                        "wait_timeout_secs":arg_u64(args,"timeout_secs",1800)
                    });
                    for key in [
                        "model",
                        "provider",
                        "reasoning_effort",
                        "permission_mode",
                        "no_session_log",
                        "run_timeout_secs",
                        "queue_timeout_secs",
                    ] {
                        if let Some(v) = args.get(key) {
                            worker[key] = v.clone();
                        }
                    }
                    let result = spawn_agent_tool(ctx, scope, &worker).await?;
                    success = result["status"] == "completed";
                    workers.push(result);
                    if !success {
                        break;
                    }
                }
                return Ok(json!({"team_id":team.id,"orchestrator_agent_id":null,
                    "success":success,"workers":workers,"mode":"pipeline"}));
            }
            let request = DelegateRequest {
                goal,
                workspace,
                name: arg_str(args, "name").map(str::to_string),
                model_id: arg_str(args, "model").map(str::to_string),
                reasoning_effort: arg_str(args, "reasoning_effort").map(str::to_string),
                permission_mode: parse_permission(args)?,
                max_workers: arg_u64(args, "max_workers", 4) as usize,
                provider_override: None,
                no_session_log: false,
            };
            let wait = arg_bool(args, "wait", true);
            let timeout = Duration::from_secs(arg_u64(args, "timeout_secs", 1800).clamp(1, 7200));
            let handle = ctx
                .orchestrator
                .delegate(request, wait)
                .await
                .context("failed to start delegated orchestration")?;
            if wait {
                let orchestrator_agent_id = handle.orchestrator_agent_id.clone();
                let report = ctx
                    .orchestrator
                    .await_report(handle, timeout)
                    .await
                    .context("delegated orchestration failed")?;
                let workers: Vec<Value> = manager
                    .list_agents(Some(&report.team_id))
                    .iter()
                    .filter(|a| a.role == AgentRole::Worker)
                    .map(snapshot_json)
                    .collect();
                let _ = ctx.manager.stop_agent(&orchestrator_agent_id).await;
                Ok(json!({
                    "team_id": report.team_id,
                    "orchestrator_agent_id": report.orchestrator_agent_id,
                    "success": report.success,
                    "summary": report.summary,
                    "workers": workers,
                }))
            } else {
                Ok(json!({
                    "team_id": handle.team_id,
                    "orchestrator_agent_id": handle.orchestrator_agent_id,
                    "status": handle.orchestrator.status.as_str(),
                    "agent": snapshot_json(&handle.orchestrator),
                }))
            }
        }
        "mct_complete_orchestration" => {
            let Scope::Orchestrator {
                token,
                team_id,
                orchestrator_agent_id,
            } = scope
            else {
                anyhow::bail!("mct_complete_orchestration requires the orchestrator scope");
            };
            let summary = arg_str(args, "summary")
                .context("summary is required")?
                .to_string();
            let success = arg_bool(args, "success", true);
            let workers: Vec<String> = manager
                .list_agents(Some(team_id))
                .iter()
                .filter(|a| a.role == AgentRole::Worker)
                .map(|a| a.agent_id.clone())
                .collect();
            ctx.orchestrator.registry.complete(
                token,
                mct_core::orchestrator::OrchestrationReport {
                    team_id: team_id.clone(),
                    orchestrator_agent_id: orchestrator_agent_id.clone(),
                    summary: summary.clone(),
                    success,
                    workers: workers.clone(),
                },
            )?;
            Ok(json!({
                "team_id": team_id,
                "orchestrator_agent_id": orchestrator_agent_id,
                "success": success,
                "summary": summary,
                "workers": workers,
            }))
        }
        _ => anyhow::bail!("unhandled tool {name}"),
    }
}

fn enforce_team_scope(scope: &Scope, agent_team_id: &str) -> Result<()> {
    if let Scope::Orchestrator { team_id, .. } = scope {
        anyhow::ensure!(
            team_id == agent_team_id,
            "agent belongs to a different team than this orchestrator's delegation"
        );
    }
    Ok(())
}

async fn spawn_agent_tool(ctx: &ToolContext, scope: &Scope, args: &Value) -> Result<Value> {
    let manager = &ctx.manager;
    let prompt = arg_str(args, "prompt")
        .context("prompt is required")?
        .to_string();

    let orchestrator_token = match scope {
        Scope::Orchestrator { token, .. } => Some(token.clone()),
        Scope::External => None,
    };
    let (team_id, parent_agent_id, fallback_workspace) = match scope {
        Scope::Orchestrator {
            team_id,
            orchestrator_agent_id,
            ..
        } => {
            if let Some(requested) = arg_str(args, "team_id") {
                anyhow::ensure!(
                    requested == team_id,
                    "orchestrator workers must belong to the delegated team {team_id}"
                );
            }
            let token = orchestrator_token.as_deref().unwrap_or_default();
            let context = ctx
                .orchestrator
                .registry
                .context_for(token)
                .context("delegation expired or unknown")?;
            let workers = ctx
                .orchestrator
                .registry
                .worker_count(manager, &context.token);
            anyhow::ensure!(
                workers < context.max_workers,
                "worker limit reached for this delegation (max {}); wait for or stop a worker first",
                context.max_workers
            );
            (
                Some(team_id.clone()),
                Some(orchestrator_agent_id.clone()),
                context.workspace.clone(),
            )
        }
        Scope::External => (
            arg_str(args, "team_id").map(str::to_string),
            None,
            std::env::current_dir()?,
        ),
    };

    let team_workspace = team_id
        .as_deref()
        .and_then(|id| manager.get_team(id))
        .map(|t| PathBuf::from(t.workspace));
    let workspace = workspace_arg(args, &team_workspace.unwrap_or(fallback_workspace))?;

    if let Some(token) = &orchestrator_token {
        let context_workspace = ctx
            .orchestrator
            .registry
            .context_for(token)
            .map(|c| c.workspace.clone())
            .unwrap_or_default();
        anyhow::ensure!(
            is_within(&context_workspace, &workspace),
            "orchestrator workers must run inside the delegated workspace {}",
            context_workspace.display()
        );
    }

    let mut request = SpawnAgentRequest::worker(prompt, workspace);
    request.team_id = team_id;
    request.parent_agent_id = parent_agent_id;
    request.model_id = arg_str(args, "model").map(str::to_string);
    request.provider_id = arg_str(args, "provider").map(str::to_string);
    request.reasoning_effort = arg_str(args, "reasoning_effort").map(str::to_string);
    request.permission_mode = parse_permission(args)?;
    request.no_session_log = arg_bool(args, "no_session_log", false);
    if request.no_session_log {
        // Ephemeral hosts cannot take a provider model selection with
        // a durable profile route; echo runs stay model-less.
        if arg_str(args, "provider") == Some("echo") {
            request.model_id = None;
        }
    }

    if let Some(value) = args.get("run_timeout_secs") {
        let secs = value
            .as_u64()
            .filter(|n| (1..=86400).contains(n))
            .context("run_timeout_secs must be within 1..=86400")?;
        request.run_timeout = Some(Duration::from_secs(secs));
    }
    request.result_schema = args.get("result_schema").cloned();
    if let Some(dep) = args.get("depends_on") {
        let id = dep.as_str().context("depends_on must be an agent ID")?;
        let previous = manager.get_agent(id).context("unknown dependency")?;
        enforce_team_scope(scope, &previous.team_id)?;
        anyhow::ensure!(
            request.team_id.as_deref() == Some(&previous.team_id),
            "dependency requires same explicit team_id"
        );
        let result = if previous.status.is_terminal() {
            previous
        } else {
            manager
                .wait_agent(
                    id,
                    Duration::from_secs(
                        arg_u64(args, "dependency_timeout_secs", 600).clamp(1, 86400),
                    ),
                )
                .await?
        };
        anyhow::ensure!(
            result.status == mct_core::AgentStatus::Completed,
            "dependency did not complete successfully"
        );
    }
    let queue = arg_bool(args, "queue", false)
        .then(|| Duration::from_secs(arg_u64(args, "queue_timeout_secs", 600).clamp(1, 86400)));
    let resume = arg_str(args, "resume_agent_id");
    anyhow::ensure!(
        matches!(scope, Scope::External) || (queue.is_none() && resume.is_none()),
        "queue and resume require external scope"
    );
    anyhow::ensure!(
        resume.is_none() || request.team_id.is_some(),
        "resume requires explicit team_id"
    );
    let snap = manager.spawn_with_options(request, queue, resume).await?;
    if arg_bool(args, "wait", false) {
        let timeout = Duration::from_secs(
            arg_u64(
                args,
                "wait_timeout_secs",
                arg_u64(args, "timeout_secs", 600),
            )
            .clamp(1, 86400),
        );
        let waited = manager.wait_agent(&snap.agent_id, timeout).await?;
        Ok(snapshot_json(&waited))
    } else {
        Ok(snapshot_json(&snap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_workspace_checks() {
        let base = std::env::temp_dir();
        assert!(is_within(&base, &base.join("sub")));
        assert!(is_within(&base, &base));
        assert!(!is_within(&base.join("a"), &base.join("b")));
    }
}
