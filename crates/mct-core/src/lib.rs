//! MCT domain core: teams, agents, approvals, settings, storage and
//! the delegated Muse orchestrator service.

pub mod approvals;
pub mod manager;
pub mod models;
pub mod orchestrator;
pub mod settings;
pub mod storage;

pub use approvals::ApprovalQueue;
pub use manager::{SpawnAgentRequest, TeamManager, DEFAULT_EFFORT};
pub use models::{
    pick_choice, AgentDelta, AgentRole, AgentSnapshot, AgentStatus, ApprovalItem, AuditEntry,
    CoreEvent, PermissionMode, Team, TimelineItem,
};
pub use orchestrator::{
    DelegateRequest, DelegationContext, DelegationHandle, DelegationRegistry, OrchestrationReport,
    OrchestratorService, MCP_SERVER_NAME,
};
pub use settings::{AppSettings, SharedSettings, DEFAULT_MCP_PORT};
pub use storage::{AuditStore, HistoryStore};

use std::sync::Arc;
use tokio::sync::broadcast;

/// Build a fully wired core stack (events bus, queue, audit, manager).
pub fn build_core(
    settings: AppSettings,
) -> (
    Arc<TeamManager>,
    SharedSettings,
    broadcast::Sender<CoreEvent>,
) {
    let (events, _rx) = broadcast::channel::<CoreEvent>(1024);
    let approvals = Arc::new(ApprovalQueue::new(events.clone()));
    let audit = Arc::new(AuditStore::new(AuditStore::default_path(), events.clone()));
    let history = Arc::new(storage::HistoryStore::new(
        storage::HistoryStore::default_path(),
    ));
    let shared = settings::shared(settings);
    let manager = Arc::new(TeamManager::new(
        shared.clone(),
        approvals,
        audit,
        history,
        events.clone(),
    ));
    (manager, shared, events)
}
