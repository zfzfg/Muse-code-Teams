//! Lightweight append-only audit history (JSONL under the data dir).
//!
//! Deliberately dependency-light (no SQLite engine): one JSON object
//! per line, capped in-memory ring for the UI. Swap for SQLite later
//! without changing the `AuditStore` API.

use crate::models::{now_rfc3339, AgentSnapshot, AuditEntry, CoreEvent};
use anyhow::Result;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use tokio::sync::broadcast;

const MAX_MEMORY_ENTRIES: usize = 500;

pub struct AuditStore {
    path: PathBuf,
    entries: Mutex<VecDeque<AuditEntry>>,
    events: broadcast::Sender<CoreEvent>,
}

impl AuditStore {
    pub fn new(path: PathBuf, events: broadcast::Sender<CoreEvent>) -> Self {
        let store = Self {
            path,
            entries: Mutex::new(VecDeque::new()),
            events,
        };
        store.load_existing();
        store
    }

    pub fn default_path() -> PathBuf {
        crate::settings::data_dir().join("audit.jsonl")
    }

    fn load_existing(&self) {
        if let Ok(text) = std::fs::read_to_string(&self.path) {
            let mut guard = self.entries.lock();
            for line in text.lines() {
                if let Ok(entry) = serde_json::from_str::<AuditEntry>(line) {
                    guard.push_back(entry);
                }
            }
            while guard.len() > MAX_MEMORY_ENTRIES {
                guard.pop_front();
            }
        }
    }

    pub fn record(&self, mut entry: AuditEntry) {
        if entry.id.is_empty() {
            entry.id = uuid::Uuid::now_v7().to_string();
        }
        if entry.at.is_empty() {
            entry.at = now_rfc3339();
        }
        {
            let mut guard = self.entries.lock();
            guard.push_back(entry.clone());
            while guard.len() > MAX_MEMORY_ENTRIES {
                guard.pop_front();
            }
        }
        // Best-effort persistence; memory + UI event still happen.
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            if let Ok(line) = serde_json::to_string(&entry) {
                let _ = writeln!(file, "{line}");
            }
        }
        let _ = self.events.send(CoreEvent {
            kind: "audit".to_string(),
            agent_id: entry.agent_id.clone(),
            team_id: entry.team_id.clone(),
            agent: None,
            approval: None,
            user_input: None,
            audit: Some(entry),
            message: None,
            delta: None,
            at: now_rfc3339(),
        });
    }

    pub fn recent(&self, limit: usize) -> Vec<AuditEntry> {
        let guard = self.entries.lock();
        let skip = guard.len().saturating_sub(limit);
        guard.iter().skip(skip).cloned().collect()
    }

    pub fn flush(&self) -> Result<()> {
        Ok(())
    }
}

/// Append-only JSONL history of finished agent snapshots (AP-14).
/// On startup the latest snapshot per agent id is reloaded (max
/// 200) so completed agents survive an app restart.
pub struct HistoryStore {
    path: PathBuf,
    entries: Mutex<Vec<AgentSnapshot>>,
}

const MAX_HISTORY: usize = 200;
const MAX_HISTORY_OUTPUT_BYTES: usize = 16 * 1024;

fn truncate_front(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    let mut cut = text.len() - max_bytes;
    while cut < text.len() && !text.is_char_boundary(cut) {
        cut += 1;
    }
    text[cut..].to_string()
}

impl HistoryStore {
    pub fn new(path: PathBuf) -> Self {
        let mut by_id: Vec<AgentSnapshot> = Vec::new();
        if let Ok(text) = std::fs::read_to_string(&path) {
            for line in text.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                if let Ok(mut snap) = serde_json::from_str::<AgentSnapshot>(line) {
                    snap.historical = true;
                    if let Some(existing) = by_id.iter_mut().find(|s| s.agent_id == snap.agent_id) {
                        *existing = snap;
                    } else {
                        by_id.push(snap);
                    }
                }
            }
        }
        if by_id.len() > MAX_HISTORY {
            by_id.drain(..by_id.len() - MAX_HISTORY);
        }
        Self {
            path,
            entries: Mutex::new(by_id),
        }
    }

    pub fn default_path() -> PathBuf {
        if let Ok(override_path) = std::env::var("MCT_HISTORY_PATH") {
            if !override_path.is_empty() {
                return PathBuf::from(override_path);
            }
        }
        crate::settings::data_dir().join("history.jsonl")
    }

    /// Persist a finished snapshot, truncated (output tail 16 KB,
    /// reasoning/timeline cleared) to keep the file small.
    pub fn append(&self, snapshot: &AgentSnapshot) {
        let mut trimmed = snapshot.clone();
        trimmed.historical = true;
        trimmed.output = truncate_front(&trimmed.output, MAX_HISTORY_OUTPUT_BYTES);
        trimmed.reasoning.clear();
        trimmed.timeline.clear();
        {
            let mut guard = self.entries.lock();
            if let Some(existing) = guard.iter_mut().find(|s| s.agent_id == trimmed.agent_id) {
                *existing = trimmed.clone();
            } else {
                guard.push(trimmed.clone());
            }
            if guard.len() > MAX_HISTORY {
                let excess = guard.len() - MAX_HISTORY;
                guard.drain(..excess);
            }
        }
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(line) = serde_json::to_string(&trimmed) {
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
            {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    pub(crate) fn visit(&self, mut f: impl FnMut(&AgentSnapshot)) {
        for s in self.entries.lock().iter() {
            f(s)
        }
    }
    pub fn list(&self) -> Vec<AgentSnapshot> {
        self.entries.lock().clone()
    }

    pub fn get(&self, agent_id: &str) -> Option<AgentSnapshot> {
        self.entries
            .lock()
            .iter()
            .find(|s| s.agent_id == agent_id)
            .cloned()
    }

    pub fn clear(&self) {
        self.entries.lock().clear();
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&self.path, "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_and_recall() {
        let dir = std::env::temp_dir().join(format!("mct-audit-test-{}", std::process::id()));
        let path = dir.join("audit.jsonl");
        let (tx, _rx) = broadcast::channel(16);
        let store = AuditStore::new(path.clone(), tx);
        store.record(AuditEntry {
            id: String::new(),
            at: String::new(),
            source: "external".to_string(),
            tool: "mct_list_agents".to_string(),
            agent_id: None,
            team_id: None,
            duration_ms: Some(3),
            success: true,
            message: None,
        });
        let recent = store.recent(10);
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].tool, "mct_list_agents");
        assert!(!recent[0].id.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
