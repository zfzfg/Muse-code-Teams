//! Local authenticated MCP server without the desktop shell.
use anyhow::{Context, Result};
use mct_core::{
    build_core, manager::HostPolicy, settings, DelegationRegistry, OrchestratorService,
};
use mct_mcp::McpRuntime;
use std::{sync::Arc, time::Duration};

async fn signal() -> Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate())?;
        tokio::select! {
            _ = term.recv() => {},
            result = tokio::signal::ctrl_c() => result?,
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let path = settings::settings_path();
    let mut config: mct_core::AppSettings = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).context("invalid settings.json")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
        Err(e) => return Err(e.into()),
    };
    if std::env::var("MCT_TOKEN_STDIN").as_deref() == Ok("1") {
        let mut token = String::new();
        std::io::stdin().read_line(&mut token)?;
        anyhow::ensure!(!token.trim().is_empty(), "empty token on stdin");
        config.bearer_token = Some(token.trim().into());
    }
    if config.bearer_token_value().is_none() && !config.token_disabled {
        config.ensure_bearer_token();
        settings::save(&config)?;
    }
    config
        .bearer_token_value()
        .context("headless server requires bearer authentication in settings.json")?;
    config.mcp_enabled = true;
    if let Ok(limit) = std::env::var("MYGUI_MCT_MAX_AGENTS") {
        config.max_concurrent_agents = limit.parse().context("invalid MYGUI_MCT_MAX_AGENTS")?;
    }
    if let Ok(path) = std::env::var("MYGUI_MUSE_EXEC") {
        config.muse_path = Some(path);
    }
    if let Ok(port) = std::env::var("MYGUI_MCT_PORT") {
        config.mcp_port = port.parse()?;
    }
    if let Ok(mode) = std::env::var("MCT_PERMISSION_MODE") {
        config.default_permission_mode =
            mct_core::PermissionMode::parse(&mode).context("invalid MCT_PERMISSION_MODE")?;
    }
    config.validate()?;
    let port = config.mcp_port;
    let pin = std::env::var("MYGUI_MUSE_PIN").ok();
    if let Some(id) = &pin {
        anyhow::ensure!(
            !id.trim().is_empty() && !matches!(id.as_str(), "1" | "true" | "0" | "false"),
            "MYGUI_MUSE_PIN requires the exact model ID"
        );
    }
    let grace = std::env::var("MCT_DRAIN_SECS").map_or(Ok(600), |s| s.parse::<u64>())?;
    let (manager, shared, _) = build_core(config);
    manager.configure_host(HostPolicy {
        close_after_turn: true,
        list_output: std::env::var("MCT_LIST_OUTPUT").as_deref() == Ok("1"),
        restrict_workspace: true,
        pinned_model: pin,
        team_dir: Some(settings::data_dir().join("headless-teams")),
    })?;
    let registry = Arc::new(DelegationRegistry::new());
    let service = Arc::new(OrchestratorService::new(manager.clone(), registry.clone()));
    let server = McpRuntime::start(manager.clone(), service, registry, shared, port).await?;
    eprintln!("MCT listening on {}", server.url());
    signal().await?;
    manager.drain();
    let _ = tokio::time::timeout(Duration::from_secs(grace), async {
        while manager.active_count() > 0 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await;
    server.shutdown().await;
    manager.shutdown_all().await;
    manager.audit.flush()?;
    Ok(())
}
