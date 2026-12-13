//! Domain models shared by the MCP server, Tauri shell and frontend.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// User-facing permission mode. `denyUnmatched` is deliberately not
/// offered: upstream it blocks `goal-reminder` handling for ~60s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[derive(Default)]
pub enum PermissionMode {
    FullAccess,
    Auto,
    #[default]
    Supervised,
}

impl PermissionMode {
    /// MSP `approvalMode` wire value.
    pub fn approval_mode(&self) -> &'static str {
        match self {
            PermissionMode::FullAccess => "allowAll",
            PermissionMode::Auto | PermissionMode::Supervised => "promptUnmatched",
        }
    }

    /// MSP `permissionProfile` wire value (selected explicitly; the
    /// host default need not match the chosen mode).
    pub fn permission_profile(&self) -> &'static str {
        match self {
            PermissionMode::FullAccess => ":unrestricted",
            PermissionMode::Auto => ":auto-review",
            PermissionMode::Supervised => ":ask-me",
        }
    }

    /// Extra `muse serve` flags for this mode.
    pub fn serve_flags(&self) -> Vec<String> {
        match self {
            PermissionMode::FullAccess => {
                vec![
                    "--trust-workspace".to_string(),
                    "--disable-sandbox".to_string(),
                ]
            }
            PermissionMode::Auto | PermissionMode::Supervised => {
                vec!["--trust-workspace".to_string()]
            }
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            PermissionMode::FullAccess => "full-access",
            PermissionMode::Auto => "auto",
            PermissionMode::Supervised => "supervised",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "full-access" | "full_access" | "fullAccess" => Some(Self::FullAccess),
            "auto" => Some(Self::Auto),
            "supervised" => Some(Self::Supervised),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentRole {
    Worker,
    Orchestrator,
}

impl AgentRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            AgentRole::Worker => "worker",
            AgentRole::Orchestrator => "orchestrator",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Starting,
    Running,
    WaitingApproval,
    WaitingInput,
    Completed,
    Failed,
    Stopped,
}

impl AgentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            AgentStatus::Starting => "starting",
            AgentStatus::Running => "running",
            AgentStatus::WaitingApproval => "waiting_approval",
            AgentStatus::WaitingInput => "waiting_input",
            AgentStatus::Completed => "completed",
            AgentStatus::Failed => "failed",
            AgentStatus::Stopped => "stopped",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            AgentStatus::Completed | AgentStatus::Failed | AgentStatus::Stopped
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub goal: Option<String>,
    pub workspace: String,
    pub permission_mode: PermissionMode,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallRecord {
    pub item_id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
}

/// One entry in an agent's chronological timeline (AP-11):
/// reasoning, output and tool items in the order they happened.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineItem {
    pub id: String,
    /// `reasoning` | `output` | `tool`
    pub kind: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSnapshot {
    pub agent_id: String,
    pub team_id: String,
    pub role: AgentRole,
    pub session_id: String,
    pub status: AgentStatus,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    pub permission_mode: PermissionMode,
    pub workspace: String,
    pub prompt: String,
    #[serde(default)]
    pub parent_agent_id: Option<String>,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub reasoning: String,
    #[serde(default)]
    pub tool_calls: Vec<ToolCallRecord>,
    #[serde(default)]
    pub timeline: Vec<TimelineItem>,
    #[serde(default)]
    pub input_tokens: Option<i64>,
    #[serde(default)]
    pub output_tokens: Option<i64>,
    #[serde(default)]
    pub total_tokens: Option<i64>,
    #[serde(default)]
    pub context_used: Option<i64>,
    #[serde(default)]
    pub initial_context_used: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startup_bytes: Option<Value>,
    #[serde(default)]
    pub context_window: Option<i64>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub result_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Monotonic per-agent delta sequence (last applied delta).
    #[serde(default)]
    pub seq: u64,
    /// True for snapshots reloaded from the persisted history file
    /// after a restart (no live connection, AP-14).
    #[serde(default)]
    pub historical: bool,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub finished_at: Option<String>,
}

impl AgentSnapshot {
    /// Tail-capped output so a long run cannot bloat IPC payloads.
    pub fn append_output(&mut self, text: &str) {
        self.output.push_str(text);
        cap_tail(&mut self.output, 512 * 1024);
    }

    pub fn append_reasoning(&mut self, text: &str) {
        self.reasoning.push_str(text);
        cap_tail(&mut self.reasoning, 256 * 1024);
    }
}

fn cap_tail(text: &mut String, max_bytes: usize) {
    if text.len() > max_bytes {
        let mut cut = text.len() - max_bytes;
        while cut < text.len() && !text.is_char_boundary(cut) {
            cut += 1;
        }
        text.drain(..cut);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    Decided,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalChoiceView {
    pub choice_id: String,
    pub label: String,
    #[serde(default)]
    pub decision: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub accepts_feedback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalItem {
    /// MSP `approvalId`.
    pub id: String,
    pub agent_id: String,
    pub session_id: String,
    /// Opaque MSP requirement ref, echoed back unchanged on decide.
    pub requirement_id: Value,
    pub choices: Vec<ApprovalChoiceView>,
    pub status: ApprovalStatus,
    #[serde(default)]
    pub tool_name: Option<String>,
    #[serde(default)]
    pub subject_summary: Option<String>,
    #[serde(default)]
    pub reviewer_reason: Option<String>,
    #[serde(default)]
    pub raw_params: Option<Value>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInputItem {
    /// MSP `userInputId`.
    pub id: String,
    pub agent_id: String,
    pub session_id: String,
    /// MSP questions array (verbatim).
    pub questions: Value,
    pub status: ApprovalStatus,
    pub created_at: String,
}

/// Rank a choice for "pick the least-privilege matching option":
/// once(0) < once+amendment(1) < session(2) < localPersistent(4).
pub fn choice_rank(choice: &ApprovalChoiceView) -> i32 {
    let scope_rank = match choice.scope.as_deref() {
        Some("once") => 0,
        Some("session") => 2,
        Some("localPersistent") => 4,
        _ => 3,
    };
    let decision = choice.decision.as_deref().unwrap_or("");
    // Amendment decisions carry a policy-change flavour (+1), mirroring
    // the t3code ranking.
    let amendment_bonus = if decision.contains("Amendment") { 1 } else { 0 };
    scope_rank + amendment_bonus
}

/// Pick the lowest-ranked choice for allow (`want_allow=true`) or deny.
/// Falls back to `abort` when no decline choice exists (shell approvals
/// offer abort instead of denied).
pub fn pick_choice(choices: &[ApprovalChoiceView], want_allow: bool) -> Option<String> {
    let is_allow = |c: &ApprovalChoiceView| {
        matches!(
            c.decision.as_deref(),
            Some("approved" | "approvedForSession" | "approvedPolicyAmendment")
        )
    };
    let is_deny = |c: &ApprovalChoiceView| {
        matches!(
            c.decision.as_deref(),
            Some("denied" | "deniedPolicyAmendment")
        )
    };
    let is_abort = |c: &ApprovalChoiceView| c.decision.as_deref() == Some("abort");
    let mut candidates: Vec<&ApprovalChoiceView> = choices
        .iter()
        .filter(|c| {
            if want_allow {
                is_allow(c)
            } else {
                is_deny(c) || is_abort(c)
            }
        })
        .collect();
    if !want_allow {
        // Prefer an explicit deny over abort at equal rank.
        let has_deny = candidates.iter().any(|c| is_deny(c));
        if has_deny {
            candidates.retain(|c| is_deny(c));
        }
    }
    candidates.sort_by_key(|c| choice_rank(c));
    candidates.first().map(|c| c.choice_id.clone())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: String,
    pub at: String,
    /// `external`, `orchestrator`, `ui` or `system`.
    pub source: String,
    pub tool: String,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub team_id: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<i64>,
    pub success: bool,
    #[serde(default)]
    pub message: Option<String>,
}

/// Incremental output chunk for one agent. Deltas replace the old
/// full-snapshot-per-token events: the frontend appends
/// `output_append` / `reasoning_append` (with the same tail caps as
/// the snapshot) instead of receiving up to ~768 KB per token.
/// `seq_from..=seq` is the covered sequence range — the event bridge
/// coalesces bursts into one delta, so the frontend detects real
/// gaps via `seq_from` (expected = last applied + 1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentDelta {
    pub agent_id: String,
    #[serde(default)]
    pub item_id: Option<String>,
    #[serde(default)]
    pub output_append: Option<String>,
    #[serde(default)]
    pub reasoning_append: Option<String>,
    #[serde(default)]
    pub status: Option<AgentStatus>,
    pub seq_from: u64,
    pub seq: u64,
}

/// Event pushed to the Tauri frontend (and reused in-process).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreEvent {
    /// `agent-updated` | `approval-updated` | `audit` | `team-updated` | `mcp-status`
    pub kind: String,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub team_id: Option<String>,
    #[serde(default)]
    pub agent: Option<AgentSnapshot>,
    #[serde(default)]
    pub approval: Option<ApprovalItem>,
    #[serde(default)]
    pub user_input: Option<UserInputItem>,
    #[serde(default)]
    pub audit: Option<AuditEntry>,
    #[serde(default)]
    pub delta: Option<AgentDelta>,
    #[serde(default)]
    pub message: Option<String>,
    pub at: String,
}

impl CoreEvent {
    pub fn agent_updated(snapshot: AgentSnapshot) -> Self {
        let (agent_id, team_id) = (
            Some(snapshot.agent_id.clone()),
            Some(snapshot.team_id.clone()),
        );
        Self {
            kind: "agent-updated".to_string(),
            agent_id,
            team_id,
            agent: Some(snapshot),
            approval: None,
            user_input: None,
            audit: None,
            delta: None,
            message: None,
            at: now_rfc3339(),
        }
    }

    pub fn agent_delta(delta: AgentDelta) -> Self {
        Self {
            kind: "agent-delta".to_string(),
            agent_id: Some(delta.agent_id.clone()),
            team_id: None,
            agent: None,
            approval: None,
            user_input: None,
            audit: None,
            delta: Some(delta),
            message: None,
            at: now_rfc3339(),
        }
    }
}

pub fn now_rfc3339() -> String {
    // Std-only timestamp: seconds since epoch formatted as RFC3339 UTC.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_rfc3339(secs)
}

fn format_unix_rfc3339(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Howard Hinnant's civil-from-days algorithm (days since 1970-01-01).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_mapping() {
        assert_eq!(PermissionMode::FullAccess.approval_mode(), "allowAll");
        assert_eq!(
            PermissionMode::FullAccess.permission_profile(),
            ":unrestricted"
        );
        assert_eq!(PermissionMode::Auto.permission_profile(), ":auto-review");
        assert_eq!(PermissionMode::Supervised.permission_profile(), ":ask-me");
        assert!(PermissionMode::FullAccess
            .serve_flags()
            .contains(&"--disable-sandbox".to_string()));
        assert_eq!(
            PermissionMode::parse("full-access"),
            Some(PermissionMode::FullAccess)
        );
        assert_eq!(PermissionMode::parse("denyUnmatched"), None);
    }

    #[test]
    fn choice_picking_prefers_once_and_deny_over_abort() {
        let choices = vec![
            ApprovalChoiceView {
                choice_id: "persist".into(),
                label: "Always".into(),
                decision: Some("approvedPolicyAmendment".into()),
                scope: Some("localPersistent".into()),
                accepts_feedback: false,
            },
            ApprovalChoiceView {
                choice_id: "session".into(),
                label: "Session".into(),
                decision: Some("approvedForSession".into()),
                scope: Some("session".into()),
                accepts_feedback: false,
            },
            ApprovalChoiceView {
                choice_id: "once".into(),
                label: "Once".into(),
                decision: Some("approved".into()),
                scope: Some("once".into()),
                accepts_feedback: true,
            },
            ApprovalChoiceView {
                choice_id: "abort".into(),
                label: "Abort".into(),
                decision: Some("abort".into()),
                scope: Some("once".into()),
                accepts_feedback: false,
            },
            ApprovalChoiceView {
                choice_id: "deny".into(),
                label: "Deny".into(),
                decision: Some("denied".into()),
                scope: Some("once".into()),
                accepts_feedback: true,
            },
        ];
        assert_eq!(pick_choice(&choices, true).as_deref(), Some("once"));
        assert_eq!(pick_choice(&choices, false).as_deref(), Some("deny"));
        let no_deny = &choices[..4];
        assert_eq!(pick_choice(no_deny, false).as_deref(), Some("abort"));
    }

    #[test]
    fn rfc3339_epoch_and_known_date() {
        assert_eq!(format_unix_rfc3339(0), "1970-01-01T00:00:00Z");
        // 2026-12-11T00:00:00Z == 1796947200
        assert_eq!(format_unix_rfc3339(1_796_947_200), "2026-12-11T00:00:00Z");
    }
}
