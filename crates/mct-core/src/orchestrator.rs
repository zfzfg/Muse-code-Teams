//! Delegated Muse orchestrator (mode B).
//!
//! `delegate()` creates a team, registers an ephemeral token bound to
//! that team/workspace/worker-limit, then spawns a Muse *orchestrator*
//! agent whose `sessionMcp` config points at
//! `http://127.0.0.1:<port>/mcp/orchestrator/<token>` (mode
//! `optional`). The MCP server enforces that this token can only call
//! worker tools — never `mct_delegate_orchestration` again.

use crate::manager::{SpawnAgentRequest, TeamManager};
use crate::models::{AgentRole, AgentSnapshot, PermissionMode};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;

pub const MCP_SERVER_NAME: &str = "muse-code-teams";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestrationReport {
    pub team_id: String,
    pub orchestrator_agent_id: String,
    pub summary: String,
    pub success: bool,
    #[serde(default)]
    pub workers: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DelegationContext {
    pub token: String,
    pub team_id: String,
    pub orchestrator_agent_id: String,
    pub workspace: PathBuf,
    pub max_workers: usize,
}

struct DelegationSlot {
    context: DelegationContext,
    report_tx: Option<oneshot::Sender<OrchestrationReport>>,
}

/// Token registry consulted by the MCP server on every orchestrator
/// request (scope, team binding and worker limit enforcement).
#[derive(Default)]
pub struct DelegationRegistry {
    slots: Mutex<HashMap<String, DelegationSlot>>,
}

impl DelegationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &self,
        context: DelegationContext,
        report_tx: oneshot::Sender<OrchestrationReport>,
    ) {
        self.slots.lock().unwrap().insert(
            context.token.clone(),
            DelegationSlot {
                context,
                report_tx: Some(report_tx),
            },
        );
    }

    pub fn context_for(&self, token: &str) -> Option<DelegationContext> {
        self.slots
            .lock()
            .unwrap()
            .get(token)
            .map(|s| s.context.clone())
    }

    pub fn is_valid(&self, token: &str) -> bool {
        self.slots.lock().unwrap().contains_key(token)
    }

    /// Deliver the final report (idempotent: first report wins).
    pub fn complete(&self, token: &str, report: OrchestrationReport) -> Result<()> {
        let sender = {
            let mut guard = self.slots.lock().unwrap();
            let Some(slot) = guard.get_mut(token) else {
                anyhow::bail!("unknown or expired orchestrator token");
            };
            slot.report_tx.take()
        };
        match sender {
            Some(tx) => {
                let _ = tx.send(report);
                Ok(())
            }
            None => anyhow::bail!("orchestration already completed for this token"),
        }
    }

    pub fn remove(&self, token: &str) {
        self.slots.lock().unwrap().remove(token);
    }

    pub fn count(&self) -> usize {
        self.slots.lock().unwrap().len()
    }

    /// Worker agents currently belonging to the delegation's team.
    pub fn worker_count(&self, manager: &TeamManager, token: &str) -> usize {
        let Some(ctx) = self.context_for(token) else {
            return 0;
        };
        manager
            .list_agents(Some(&ctx.team_id))
            .iter()
            .filter(|a| a.role == AgentRole::Worker)
            .count()
    }
}

#[derive(Debug, Clone)]
pub struct DelegateRequest {
    pub goal: String,
    pub workspace: PathBuf,
    pub name: Option<String>,
    pub model_id: Option<String>,
    pub reasoning_effort: Option<String>,
    pub permission_mode: Option<PermissionMode>,
    pub max_workers: usize,
    pub provider_override: Option<String>,
    pub no_session_log: bool,
}

#[derive(Debug)]
pub struct DelegationHandle {
    pub team_id: String,
    pub orchestrator_agent_id: String,
    pub orchestrator: AgentSnapshot,
    pub report_rx: Option<oneshot::Receiver<OrchestrationReport>>,
}

pub struct OrchestratorService {
    manager: Arc<TeamManager>,
    pub registry: Arc<DelegationRegistry>,
}

impl OrchestratorService {
    pub fn new(manager: Arc<TeamManager>, registry: Arc<DelegationRegistry>) -> Self {
        Self { manager, registry }
    }

    pub fn manager(&self) -> &Arc<TeamManager> {
        &self.manager
    }

    /// Start a delegated orchestration. The returned handle carries
    /// the report receiver when `wait_receiver` is true.
    pub async fn delegate(
        &self,
        request: DelegateRequest,
        wait_receiver: bool,
    ) -> Result<DelegationHandle> {
        anyhow::ensure!(!request.goal.trim().is_empty(), "goal must not be empty");
        let max_workers = request.max_workers.clamp(1, 16);
        let port = self.manager.settings().mcp_port;
        let team = self.manager.create_team(
            request.name.clone(),
            Some(request.goal.clone()),
            request.workspace.clone(),
            request.permission_mode,
        );
        let token = uuid::Uuid::now_v7().simple().to_string()
            + &uuid::Uuid::now_v7().simple().to_string()[..8];
        let (report_tx, report_rx) = oneshot::channel::<OrchestrationReport>();
        // Register before spawning so early tool calls already resolve.
        // orchestrator_agent_id is patched in after the spawn below.
        self.registry.register(
            DelegationContext {
                token: token.clone(),
                team_id: team.id.clone(),
                orchestrator_agent_id: String::new(),
                workspace: request.workspace.clone(),
                max_workers,
            },
            report_tx,
        );

        let orchestrator_url = format!("http://127.0.0.1:{port}/mcp/orchestrator/{token}");
        let servers = json!({
            MCP_SERVER_NAME: {
                "transport": "streamableHttp",
                "mode": "optional",
                "url": orchestrator_url,
            }
        });
        let instructions = orchestrator_instructions(&team.id, max_workers);
        let prompt = format!(
            "You are the delegated orchestrator for this goal:\n\n{}\n\n\
             Work through the available muse-code-teams MCP tools. Spawn workers with \
             mct_spawn_agent (team_id \"{}\"), track them with mct_get_agent_status, \
             steer with mct_steer_agent, and finish by calling \
             mct_complete_orchestration exactly once with a structured summary. \
             Do not attempt to delegate further orchestration.",
            request.goal, team.id
        );
        let spawn_request = SpawnAgentRequest {
            team_id: Some(team.id.clone()),
            role: AgentRole::Orchestrator,
            prompt,
            workspace: request.workspace.clone(),
            model_id: request.model_id.clone(),
            provider_id: None,
            reasoning_effort: request.reasoning_effort.clone(),
            permission_mode: request.permission_mode,
            parent_agent_id: None,
            session_mcp_servers: Some(servers),
            developer_prefix: Some(instructions),
            provider_override: request.provider_override.clone(),
            no_session_log: request.no_session_log,
        };
        let orchestrator = match self.manager.spawn_agent(spawn_request).await {
            Ok(snap) => snap,
            Err(err) => {
                self.registry.remove(&token);
                return Err(err).context("failed to start orchestrator agent");
            }
        };
        // Patch the orchestrator id into the registry context.
        {
            let mut slots = self.registry.slots.lock().unwrap();
            if let Some(slot) = slots.get_mut(&token) {
                slot.context.orchestrator_agent_id = orchestrator.agent_id.clone();
            }
        }
        Ok(DelegationHandle {
            team_id: team.id.clone(),
            orchestrator_agent_id: orchestrator.agent_id.clone(),
            orchestrator,
            report_rx: if wait_receiver { Some(report_rx) } else { None },
        })
    }

    /// Await the structured report, an orchestrator turn failure, or
    /// the timeout — whichever comes first.
    pub async fn await_report(
        &self,
        handle: DelegationHandle,
        timeout: Duration,
    ) -> Result<OrchestrationReport> {
        let DelegationHandle {
            team_id,
            orchestrator_agent_id,
            report_rx,
            ..
        } = handle;
        let Some(mut rx) = report_rx else {
            anyhow::bail!("no report channel for this delegation");
        };
        let manager = self.manager.clone();
        let agent_id = orchestrator_agent_id.clone();
        tokio::select! {
            report = &mut rx => {
                match report {
                    Ok(report) => Ok(report),
                    Err(_) => {
                        // Channel dropped: fall back to the agent outcome.
                        let snap = manager.wait_agent(&agent_id, Duration::from_secs(5)).await?;
                        Ok(report_from_snapshot(team_id, &snap))
                    }
                }
            }
            waited = manager.wait_agent(&agent_id, timeout) => {
                match waited {
                    Ok(snap) => Ok(report_from_snapshot(team_id, &snap)),
                    Err(err) => Err(err).context("waiting for orchestrator report"),
                }
            }
        }
    }

    /// Stop the orchestrator host and drop its token (cleanup after a
    /// report has been collected).
    pub async fn finish(&self, token: &str, orchestrator_agent_id: &str) {
        self.registry.remove(token);
        let _ = self.manager.stop_agent(orchestrator_agent_id).await;
    }
}

pub fn report_from_snapshot(team_id: String, snap: &AgentSnapshot) -> OrchestrationReport {
    let success = snap.status == crate::models::AgentStatus::Completed;
    let summary = snap
        .result_summary
        .clone()
        .or_else(|| {
            if snap.output.trim().is_empty() {
                None
            } else {
                Some(
                    snap.output
                        .chars()
                        .rev()
                        .take(2000)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect(),
                )
            }
        })
        .or_else(|| snap.error.clone())
        .unwrap_or_else(|| format!("orchestrator ended with status {}", snap.status.as_str()));
    OrchestrationReport {
        team_id,
        orchestrator_agent_id: snap.agent_id.clone(),
        summary,
        success,
        workers: Vec::new(),
    }
}

pub fn orchestrator_instructions(team_id: &str, max_workers: usize) -> String {
    format!(
        "You are a Muse orchestrator agent managed by Muse-Code-Teams. \
         Your MCP tools (server \"{MCP_SERVER_NAME}\") let you run worker agents in team \
         \"{team_id}\": mct_spawn_agent, mct_get_agent_status, mct_wait_agents, \
         mct_steer_agent, mct_stop_agent, mct_list_agents, mct_list_models. \
         Start at most {max_workers} workers. Prefer small, parallel, independently \
         verifiable worker tasks with explicit prompts and workspaces. \
         When every worker has finished, call mct_complete_orchestration exactly once \
         with success=true or false and a concise summary of what was done, what remains, \
         and which workers produced the results. Never call \
         mct_delegate_orchestration (it is unavailable to you by design)."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_complete_is_once_only() {
        let registry = DelegationRegistry::new();
        let (tx, mut rx) = oneshot::channel();
        registry.register(
            DelegationContext {
                token: "tok".to_string(),
                team_id: "team-1".to_string(),
                orchestrator_agent_id: "agent-1".to_string(),
                workspace: PathBuf::from("."),
                max_workers: 2,
            },
            tx,
        );
        assert!(registry.is_valid("tok"));
        registry
            .complete(
                "tok",
                OrchestrationReport {
                    team_id: "team-1".to_string(),
                    orchestrator_agent_id: "agent-1".to_string(),
                    summary: "done".to_string(),
                    success: true,
                    workers: vec![],
                },
            )
            .expect("first complete");
        assert!(registry
            .complete(
                "tok",
                OrchestrationReport {
                    team_id: "team-1".to_string(),
                    orchestrator_agent_id: "agent-1".to_string(),
                    summary: "again".to_string(),
                    success: true,
                    workers: vec![],
                }
            )
            .is_err());
        let report = rx.try_recv().expect("report delivered");
        assert_eq!(report.summary, "done");
    }

    #[test]
    fn instructions_forbid_recursive_delegation() {
        let text = orchestrator_instructions("team-x", 3);
        assert!(text.contains("Never call"));
        assert!(text.contains("mct_complete_orchestration"));
    }
}
