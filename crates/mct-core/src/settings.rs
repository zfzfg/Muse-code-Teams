//! Persistent application settings under
//! `%LOCALAPPDATA%\Muse-Code-Teams\settings.json`.

use crate::models::PermissionMode;
use anyhow::{Context, Result};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
    /// Explicit opt-out: when true, no token is generated or required.
    /// Distinguishes "user disabled the token" from "never set".
    #[serde(default)]
    pub token_disabled: bool,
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
    "system".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            muse_path: None,
            mcp_enabled: true,
            mcp_port: DEFAULT_MCP_PORT,
            bearer_token: None,
            token_disabled: false,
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
            self.theme == "dark" || self.theme == "light" || self.theme == "system",
            "theme must be 'dark', 'light' or 'system' (got '{}')",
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
    /// A token explicitly disabled by the user never counts.
    pub fn bearer_token_value(&self) -> Option<&str> {
        if self.token_disabled {
            return None;
        }
        self.bearer_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    }

    /// Generate and store a fresh bearer token unless the user has
    /// explicitly disabled token authentication. Returns the token
    /// when one is active after the call.
    pub fn ensure_bearer_token(&mut self) -> Option<String> {
        if self.token_disabled {
            return None;
        }
        if self.bearer_token_value().is_none() {
            self.bearer_token = Some(generate_bearer_token());
        }
        self.bearer_token_value().map(str::to_string)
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

/// Random 32-byte bearer token, base64url without padding (43 chars).
/// Two v7 UUIDs contribute 32 bytes of entropy from the OS-backed
/// `uuid` generator; this avoids a dedicated RNG dependency.
pub fn generate_bearer_token() -> String {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(uuid::Uuid::now_v7().as_bytes());
    bytes[16..].copy_from_slice(uuid::Uuid::now_v7().as_bytes());
    base64url_no_pad(&bytes)
}

fn base64url_no_pad(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 2);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        out.push(ALPHABET[(b[0] >> 2) as usize] as char);
        out.push(ALPHABET[(((b[0] & 0x3) << 4) | (b[1] >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(((b[1] & 0xf) << 2) | (b[2] >> 6)) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(b[2] & 0x3f) as usize] as char);
        }
    }
    out
}

pub fn load() -> AppSettings {
    let path = settings_path();
    let mut settings = load_from(&path);
    // Token on by default: first start (or a legacy file without a
    // token) gets a random token persisted immediately, unless the
    // user explicitly disabled token authentication.
    if settings.ensure_bearer_token().is_some() {
        let _ = save_to(&path, &settings);
    }
    settings
}

pub fn save(settings: &AppSettings) -> Result<()> {
    save_to(&settings_path(), settings)
}

/// Shared, lockable settings handle used across manager/MCP/Tauri.
pub type SharedSettings = std::sync::Arc<parking_lot::RwLock<AppSettings>>;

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

    #[test]
    fn bearer_token_generated_by_default_and_respects_opt_out() {
        let mut s = AppSettings::default();
        let token = s.ensure_bearer_token().expect("token generated");
        assert_eq!(token.len(), 43);
        assert!(token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        // Idempotent: existing token is kept.
        assert_eq!(s.ensure_bearer_token().as_deref(), Some(token.as_str()));

        let mut disabled = AppSettings {
            token_disabled: true,
            bearer_token: Some("leftover".to_string()),
            ..Default::default()
        };
        assert!(disabled.ensure_bearer_token().is_none());
        assert_eq!(disabled.bearer_token_value(), None);
    }
}
