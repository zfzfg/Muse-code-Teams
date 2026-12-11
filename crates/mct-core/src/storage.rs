//! Lightweight append-only audit history (JSONL under the data dir).
//!
//! Deliberately dependency-light (no SQLite engine): one JSON object
//! per line, capped in-memory ring for the UI. Swap for SQLite later
//! without changing the `AuditStore` API.

use crate::models::{now_rfc3339, AuditEntry, CoreEvent};
use anyhow::Result;
use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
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
            let mut guard = self.entries.lock().unwrap();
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
            let mut guard = self.entries.lock().unwrap();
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
        let guard = self.entries.lock().unwrap();
        let skip = guard.len().saturating_sub(limit);
        guard.iter().skip(skip).cloned().collect()
    }

    pub fn flush(&self) -> Result<()> {
        Ok(())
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
