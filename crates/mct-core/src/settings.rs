//! Persistent application settings under
//! `%LOCALAPPDATA%\Muse-Code-Teams\settings.json`.

use crate::models::PermissionMode;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::RwLock;

pub const DEFAULT_MCP_PORT: u16 = 47821;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub muse_path: Option<String>,
    #[serde(default = "default_true")]
    pub mcp_enabled: bool,
    #[serde(default = "default_port")]
    pub mcp_port: u16,
    #[serde(default)]
    pub bearer_token: Option<String>,
    #[serde(default)]
    pub default_permission_mode: PermissionMode,
    #[serde(default = "default_max_agents")]
    pub max_concurrent_agents: usize,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
}

fn default_true() -> bool {
    true
}
fn default_port() -> u16 {
    DEFAULT_MCP_PORT
}
fn default_max_agents() -> usize {
    8
}
fn default_language() -> String {
    "de".to_string()
}
fn default_theme() -> String {
    "dark".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            muse_path: None,
            mcp_enabled: true,
            mcp_port: DEFAULT_MCP_PORT,
            bearer_token: None,
            default_permission_mode: PermissionMode::Supervised,
            max_concurrent_agents: default_max_agents(),
            language: default_language(),
            theme: default_theme(),
            autostart: false,
            minimize_to_tray: true,
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            self.mcp_port >= 1024,
            "MCP port must be >= 1024 (got {})",
            self.mcp_port
        );
        anyhow::ensure!(
            self.language == "de" || self.language == "en",
            "language must be 'de' or 'en' (got '{}')",
            self.language
        );
        anyhow::ensure!(
            self.theme == "dark" || self.theme == "light",
            "theme must be 'dark' or 'light' (got '{}')",
            self.theme
        );
        anyhow::ensure!(
            (1..=64).contains(&self.max_concurrent_agents),
            "max_concurrent_agents must be within 1..=64 (got {})",
            self.max_concurrent_agents
        );
        Ok(())
    }

    /// Normalised bearer token (trimmed, empty means unset).
    pub fn bearer_token_value(&self) -> Option<&str> {
        self.bearer_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }
}

/// Directory holding settings/audit data.
pub fn data_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("Muse-Code-Teams");
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("muse-code-teams");
    }
    PathBuf::from(".muse-code-teams")
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn load_from(path: &std::path::Path) -> AppSettings {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    }
}

pub fn save_to(path: &std::path::Path, settings: &AppSettings) -> Result<()> {
    settings.validate()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create settings directory {}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(settings)?;
    std::fs::write(path, text)
        .with_context(|| format!("failed to write settings {}", path.display()))?;
    Ok(())
}

pub fn load() -> AppSettings {
    load_from(&settings_path())
}

pub fn save(settings: &AppSettings) -> Result<()> {
    save_to(&settings_path(), settings)
}

/// Shared, lockable settings handle used across manager/MCP/Tauri.
pub type SharedSettings = std::sync::Arc<RwLock<AppSettings>>;

pub fn shared(settings: AppSettings) -> SharedSettings {
    std::sync::Arc::new(RwLock::new(settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let s = AppSettings::default();
        assert!(s.mcp_enabled);
        assert_eq!(s.mcp_port, 47821);
        assert_eq!(s.language, "de");
        assert!(s.validate().is_ok());
    }

    #[test]
    fn roundtrip_and_validation() {
        let dir = std::env::temp_dir().join(format!("mct-settings-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let s = AppSettings {
            mcp_port: 47822,
            language: "en".to_string(),
            bearer_token: Some("secret-token".to_string()),
            ..Default::default()
        };
        save_to(&path, &s).expect("save");
        let loaded = load_from(&path);
        assert_eq!(loaded.mcp_port, 47822);
        assert_eq!(loaded.language, "en");
        assert_eq!(loaded.bearer_token_value(), Some("secret-token"));

        let bad = AppSettings {
            language: "fr".to_string(),
            ..Default::default()
        };
        assert!(bad.validate().is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
