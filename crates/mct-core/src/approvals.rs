//! Central queue for MSP `approval/request` and `userInput/request`.
//!
//! The MSP client has already sent each server request its `{}`
//! presentation receipt; items wait here until the UI (or an policy)
//! decides, at which point the manager forwards
//! `approval/decide` / `userInput/answer` on the agent connection.

use crate::models::{now_rfc3339, ApprovalItem, ApprovalStatus, CoreEvent, UserInputItem};
use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::broadcast;

#[derive(Default)]
struct State {
    approvals: HashMap<String, ApprovalItem>,
    user_inputs: HashMap<String, UserInputItem>,
    /// approvalId -> agentId reverse lookup is inside the items.
    approval_by_agent: HashMap<String, Vec<String>>,
    input_by_agent: HashMap<String, Vec<String>>,
}

pub struct ApprovalQueue {
    state: Mutex<State>,
    events: broadcast::Sender<CoreEvent>,
}

impl ApprovalQueue {
    pub fn new(events: broadcast::Sender<CoreEvent>) -> Self {
        Self {
            state: Mutex::new(State::default()),
            events,
        }
    }

    fn emit_approval(&self, item: &ApprovalItem) {
        let _ = self.events.send(CoreEvent {
            kind: "approval-updated".to_string(),
            agent_id: Some(item.agent_id.clone()),
            team_id: None,
            agent: None,
            approval: Some(item.clone()),
            user_input: None,
            audit: None,
            message: None,
            delta: None,
            at: now_rfc3339(),
        });
    }

    fn emit_input(&self, item: &UserInputItem) {
        let _ = self.events.send(CoreEvent {
            kind: "approval-updated".to_string(),
            agent_id: Some(item.agent_id.clone()),
            team_id: None,
            agent: None,
            approval: None,
            user_input: Some(item.clone()),
            audit: None,
            message: None,
            delta: None,
            at: now_rfc3339(),
        });
    }

    pub fn register_approval(&self, mut item: ApprovalItem) {
        item.status = ApprovalStatus::Pending;
        if item.created_at.is_empty() {
            item.created_at = now_rfc3339();
        }
        let snapshot = item.clone();
        {
            let mut state = self.state.lock().unwrap();
            state
                .approval_by_agent
                .entry(item.agent_id.clone())
                .or_default()
                .push(item.id.clone());
            state.approvals.insert(item.id.clone(), item);
        }
        self.emit_approval(&snapshot);
    }

    pub fn register_user_input(&self, mut item: UserInputItem) {
        item.status = ApprovalStatus::Pending;
        if item.created_at.is_empty() {
            item.created_at = now_rfc3339();
        }
        let snapshot = item.clone();
        {
            let mut state = self.state.lock().unwrap();
            state
                .input_by_agent
                .entry(item.agent_id.clone())
                .or_default()
                .push(item.id.clone());
            state.user_inputs.insert(item.id.clone(), item);
        }
        self.emit_input(&snapshot);
    }

    /// Remove and return a pending approval (marks it decided).
    pub fn take_approval(&self, approval_id: &str) -> Option<ApprovalItem> {
        let mut state = self.state.lock().unwrap();
        let mut item = state.approvals.remove(approval_id)?;
        item.status = ApprovalStatus::Decided;
        if let Some(list) = state.approval_by_agent.get_mut(&item.agent_id) {
            list.retain(|id| id != approval_id);
        }
        Some(item)
    }

    pub fn take_user_input(&self, user_input_id: &str) -> Option<UserInputItem> {
        let mut state = self.state.lock().unwrap();
        let mut item = state.user_inputs.remove(user_input_id)?;
        item.status = ApprovalStatus::Decided;
        if let Some(list) = state.input_by_agent.get_mut(&item.agent_id) {
            list.retain(|id| id != user_input_id);
        }
        Some(item)
    }

    /// Drop every pending item for an agent (stop/shutdown cleanup).
    pub fn clear_agent(&self, agent_id: &str) {
        let mut state = self.state.lock().unwrap();
        if let Some(ids) = state.approval_by_agent.remove(agent_id) {
            for id in ids {
                state.approvals.remove(&id);
            }
        }
        if let Some(ids) = state.input_by_agent.remove(agent_id) {
            for id in ids {
                state.user_inputs.remove(&id);
            }
        }
    }

    pub fn pending_approvals(&self) -> Vec<ApprovalItem> {
        let state = self.state.lock().unwrap();
        let mut items: Vec<ApprovalItem> = state.approvals.values().cloned().collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        items
    }

    pub fn pending_user_inputs(&self) -> Vec<UserInputItem> {
        let state = self.state.lock().unwrap();
        let mut items: Vec<UserInputItem> = state.user_inputs.values().cloned().collect();
        items.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        items
    }

    pub fn pending_count(&self) -> usize {
        let state = self.state.lock().unwrap();
        state.approvals.len() + state.user_inputs.len()
    }

    pub fn register_resolved_approval(&self, approval_id: &str) {
        let _ = self.take_approval(approval_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ApprovalChoiceView, CoreEvent};
    use serde_json::json;

    fn sample_approval() -> ApprovalItem {
        ApprovalItem {
            id: "appr-1".to_string(),
            agent_id: "agent-1".to_string(),
            session_id: "sess-1".to_string(),
            requirement_id: json!({"approvalId": "appr-1", "sourceIndex": 0}),
            choices: vec![ApprovalChoiceView {
                choice_id: "once".to_string(),
                label: "Allow once".to_string(),
                decision: Some("approved".to_string()),
                scope: Some("once".to_string()),
                accepts_feedback: true,
            }],
            status: ApprovalStatus::Pending,
            tool_name: Some("shell".to_string()),
            subject_summary: Some("run tests".to_string()),
            reviewer_reason: None,
            raw_params: None,
            created_at: String::new(),
        }
    }

    #[test]
    fn register_take_and_clear() {
        let (tx, mut rx) = broadcast::channel::<CoreEvent>(16);
        let queue = ApprovalQueue::new(tx);
        queue.register_approval(sample_approval());
        assert_eq!(queue.pending_count(), 1);
        assert!(rx.try_recv().is_ok());
        let taken = queue.take_approval("appr-1").expect("taken");
        assert_eq!(taken.status, ApprovalStatus::Decided);
        assert_eq!(queue.pending_count(), 0);
        assert!(queue.take_approval("appr-1").is_none());

        queue.register_approval(sample_approval());
        queue.clear_agent("agent-1");
        assert_eq!(queue.pending_count(), 0);
    }
}
