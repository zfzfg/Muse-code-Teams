//! MSP v1 wire helpers: UUIDv7 minting, Windows path canonicalisation,
//! model catalog parsing and reasoning-effort validation.
//!
//! Field names follow the stable schema exported by
//! `muse schema generate-json-schema` (see `docs/msp-schema/`).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// All reasoning-effort tiers in the MSP vocabulary (closed enum).
pub const VALID_EFFORTS: [&str; 8] = [
    "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra",
];

pub fn new_uuid_v7() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// Canonical verbatim path (`\\?\...`) for MSP `workspaceRoot(s)`.
///
/// `std::fs::canonicalize` on Windows already returns a verbatim path,
/// which fixes casing that Muse compares against. Falls back to the
/// verbatim-prefixed absolute path when the directory cannot be
/// canonicalised (e.g. it does not exist yet).
pub fn canonical_workspace(path: &Path) -> String {
    match std::fs::canonicalize(path) {
        Ok(canon) => canon.to_string_lossy().into_owned(),
        Err(_) => {
            let abs = if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir()
                    .unwrap_or_else(|_| Path::new(".").to_path_buf())
                    .join(path)
            };
            let text = abs.to_string_lossy();
            if text.starts_with(r"\\?\") {
                text.into_owned()
            } else {
                format!(r"\\?\{text}")
            }
        }
    }
}

/// Normal (non-verbatim) path for `cmd.exe` `current_dir`: Windows APIs
/// reject `\\?\` prefixes in some child-process contexts.
pub fn normal_path(path: &Path) -> std::path::PathBuf {
    let text = path.to_string_lossy();
    if let Some(stripped) = text.strip_prefix(r"\\?\UNC\") {
        return std::path::PathBuf::from(format!(r"\\{stripped}"));
    }
    if let Some(stripped) = text.strip_prefix(r"\\?\") {
        return std::path::PathBuf::from(stripped);
    }
    path.to_path_buf()
}

/// One `model/list` catalog row with full routing triple preserved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelEntry {
    #[serde(rename = "modelId")]
    pub model_id: String,
    #[serde(rename = "displayLabel", default)]
    pub display_label: Option<String>,
    #[serde(rename = "providerId", default)]
    pub provider_id: Option<String>,
    #[serde(rename = "profileId", default)]
    pub profile_id: Option<String>,
    #[serde(rename = "contextLimit", default)]
    pub context_limit: Option<i64>,
    #[serde(rename = "outputLimit", default)]
    pub output_limit: Option<i64>,
    #[serde(rename = "isDefault", default)]
    pub is_default: bool,
    #[serde(rename = "description", default)]
    pub description: Option<String>,
    /// `None` when the host reports `"unknown"` variants.
    #[serde(default)]
    pub variants: Option<Vec<String>>,
    #[serde(rename = "defaultReasoningEffort", default)]
    pub default_reasoning_effort: Option<String>,
}

impl ModelEntry {
    pub fn display_name(&self) -> &str {
        self.display_label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&self.model_id)
    }

    /// Supported efforts: explicit variants, else the full vocabulary
    /// minus `none` for provider `meta` (which aborts with exit code 2).
    pub fn supported_efforts(&self) -> Vec<String> {
        if let Some(variants) = &self.variants {
            return variants.clone();
        }
        VALID_EFFORTS
            .iter()
            .filter(|&&e| !(self.provider_id.as_deref() == Some("meta") && e == "none"))
            .map(|s| s.to_string())
            .collect()
    }
}

/// Parse a `model/list` result value into entries.
pub fn parse_model_list(result: &Value) -> Vec<ModelEntry> {
    let mut entries = Vec::new();
    let Some(models) = result.get("models").and_then(Value::as_array) else {
        return entries;
    };
    for row in models {
        let variants = match row.get("variants") {
            Some(Value::Array(items)) => Some(
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect(),
            ),
            _ => None,
        };
        let pick = |key: &str| row.get(key).and_then(Value::as_str).map(str::to_string);
        let Some(model_id) = pick("modelId") else {
            continue;
        };
        entries.push(ModelEntry {
            model_id,
            display_label: pick("displayLabel"),
            provider_id: pick("providerId"),
            profile_id: pick("profileId"),
            context_limit: row.get("contextLimit").and_then(Value::as_i64),
            output_limit: row.get("outputLimit").and_then(Value::as_i64),
            is_default: row
                .get("isDefault")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            description: pick("description"),
            variants,
            default_reasoning_effort: pick("defaultReasoningEffort"),
        });
    }
    dedupe_models(entries)
}

fn dedupe_models(entries: Vec<ModelEntry>) -> Vec<ModelEntry> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for entry in entries {
        let key = format!(
            "{}|{}|{}",
            entry.model_id,
            entry.provider_id.as_deref().unwrap_or(""),
            entry.profile_id.as_deref().unwrap_or("")
        );
        if seen.insert(key) {
            out.push(entry);
        }
    }
    out
}

/// Validate a reasoning effort for a provider/model.
///
/// Rejects `none` for provider `meta` up front (the host exits with
/// code 2) and enforces an explicit variants list when the catalog
/// provides one.
pub fn validate_reasoning_effort(
    provider_id: Option<&str>,
    effort: &str,
    variants: Option<&[String]>,
) -> Result<()> {
    anyhow::ensure!(
        VALID_EFFORTS.contains(&effort),
        "unknown reasoning effort '{effort}'; valid values: {}",
        VALID_EFFORTS.join(", ")
    );
    if provider_id == Some("meta") && effort == "none" {
        anyhow::bail!(
            "reasoning effort 'none' is not supported by provider 'meta'; \
             choose one of: {}",
            VALID_EFFORTS
                .iter()
                .filter(|&&e| e != "none")
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if let Some(list) = variants {
        anyhow::ensure!(
            list.iter().any(|v| v == effort),
            "reasoning effort '{effort}' is not offered by this model; offered: {}",
            list.join(", ")
        );
    }
    Ok(())
}

/// Validate against a catalog entry (provider + variants aware).
pub fn validate_effort_for_model(entry: &ModelEntry, effort: &str) -> Result<()> {
    validate_reasoning_effort(
        entry.provider_id.as_deref(),
        effort,
        entry.variants.as_deref(),
    )
    .with_context(|| format!("invalid reasoning effort for model {}", entry.model_id))
}

/// Find a catalog entry by model id (first match wins).
pub fn find_model<'a>(models: &'a [ModelEntry], model_id: &str) -> Option<&'a ModelEntry> {
    models.iter().find(|m| m.model_id == model_id)
}

/// `session/setModel` selection carrying the full routing triple.
pub fn model_selection(entry: &ModelEntry) -> Value {
    let mut sel = serde_json::json!({ "modelId": entry.model_id });
    if let Some(provider) = &entry.provider_id {
        sel["providerId"] = Value::String(provider.clone());
    }
    if let Some(profile) = &entry.profile_id {
        sel["profileId"] = Value::String(profile.clone());
    }
    sel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_v7_shape() {
        let id = new_uuid_v7();
        let parsed: Vec<&str> = id.split('-').collect();
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[2].len(), 4);
        assert_eq!(&parsed[2][..1], "7", "version nibble must be 7: {id}");
    }

    #[test]
    fn meta_provider_rejects_none_effort() {
        assert!(validate_reasoning_effort(Some("meta"), "none", None).is_err());
        assert!(validate_reasoning_effort(Some("meta"), "high", None).is_ok());
        assert!(validate_reasoning_effort(None, "none", None).is_ok());
    }

    #[test]
    fn variants_are_enforced() {
        let allowed = vec!["low".to_string(), "medium".to_string()];
        assert!(validate_reasoning_effort(None, "high", Some(&allowed)).is_err());
        assert!(validate_reasoning_effort(None, "low", Some(&allowed)).is_ok());
    }

    #[test]
    fn parse_model_list_handles_unknown_variants() {
        let result = serde_json::json!({
            "providerId": "meta",
            "profileId": "tbh",
            "source": "providerCatalog",
            "models": [
                {"modelId": "muse-spark-1.3", "displayLabel": "Muse Spark 1.3",
                 "providerId": "meta", "profileId": "tbh", "variants": "unknown",
                 "contextLimit": 1007997, "isDefault": true},
                {"modelId": "muse-spark-1.3", "providerId": "meta", "profileId": "tbh"}
            ]
        });
        let models = parse_model_list(&result);
        assert_eq!(models.len(), 1, "duplicate routing rows must dedupe");
        assert!(!models[0].supported_efforts().contains(&"none".to_string()));
        assert_eq!(models[0].display_name(), "Muse Spark 1.3");
    }

    #[test]
    fn normal_path_strips_verbatim_prefix() {
        assert_eq!(
            normal_path(Path::new(r"\\?\C:\work\repo")),
            Path::new(r"C:\work\repo")
        );
    }
}
