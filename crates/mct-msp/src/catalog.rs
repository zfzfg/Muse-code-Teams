//! Read-only model catalog probing via a throwaway `muse serve` host.

use crate::client::{ConnectConfig, MspConnection};
use crate::locator;
use crate::protocol::{find_model, validate_effort_for_model, ModelEntry};
use anyhow::{Context, Result};
use std::path::PathBuf;

/// Fetch the model catalog through a read-only host
/// (`--disable-shell --disable-write --no-session-log`, no
/// `sessionMcp` capability requested).
pub async fn fetch_models(
    configured_path: Option<&str>,
    provider: Option<&str>,
) -> Result<Vec<ModelEntry>> {
    let binary = locator::resolve_muse_binary(configured_path)?;
    let mut args = vec![
        "serve".to_string(),
        "--disable-shell".to_string(),
        "--disable-write".to_string(),
        "--no-session-log".to_string(),
    ];
    if let Some(p) = provider {
        args.push("--provider".to_string());
        args.push(p.to_string());
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let conn = MspConnection::connect(ConnectConfig::for_binary(binary, cwd, args))?;
    let result = async {
        conn.initialize_with(false).await?;
        conn.model_list().await
    }
    .await;
    conn.shutdown().await;
    result.context("model catalog probe failed")
}

/// Validate `effort` against the live catalog (falls back to the
/// provider-only rule when the model is not in the catalog).
pub async fn validate_effort_against_catalog(
    configured_path: Option<&str>,
    model_id: &str,
    effort: &str,
) -> Result<()> {
    let models = fetch_models(configured_path, None).await?;
    match find_model(&models, model_id) {
        Some(entry) => validate_effort_for_model(entry, effort),
        None => crate::protocol::validate_reasoning_effort(None, effort, None),
    }
}
