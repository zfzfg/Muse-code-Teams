//! Axum Streamable-HTTP MCP server on `127.0.0.1`.
//!
//! Routes:
//! - `POST /mcp`                – external scope (Claude Code et al.)
//! - `GET  /mcp`                – optional SSE keepalive stream
//! - `POST /mcp/orchestrator/{token}` – delegated-orchestrator scope
//! - `GET  /health`             – liveness + gate state for the UI
//!
//! The master ON/OFF gate is an atomic flag: when paused, every POST
//! is answered immediately with HTTP 503 / JSON-RPC `-32000` without
//! closing the listening socket, so toggling never requires a client
//! restart.

use crate::protocol::{error_response, initialize_result, success_response, Scope};
use crate::protocol::{PAUSED_ERROR_CODE, PAUSED_MESSAGE};
use crate::tools::{dispatch_tool, ToolContext, ToolProtocolError};
use anyhow::{Context, Result};
use axum::body::{Body, Bytes};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt as _;
use mct_core::manager::TeamManager;
use mct_core::orchestrator::{DelegationRegistry, OrchestratorService};
use mct_core::settings::SharedSettings;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::Arc;
use tokio::net::TcpListener;

#[derive(Clone)]
pub struct McpState {
    pub context: Arc<ToolContext>,
    pub registry: Arc<DelegationRegistry>,
    pub settings: SharedSettings,
    enabled: Arc<AtomicBool>,
    /// Actual bound port (updated after bind; requested port may be 0).
    port: Arc<AtomicU16>,
}

impl McpState {
    pub fn new(
        manager: Arc<TeamManager>,
        orchestrator: Arc<OrchestratorService>,
        registry: Arc<DelegationRegistry>,
        settings: SharedSettings,
    ) -> Self {
        let (enabled, configured_port) = {
            let guard = settings.read();
            (guard.mcp_enabled, guard.mcp_port)
        };
        Self {
            context: Arc::new(ToolContext {
                manager,
                orchestrator,
            }),
            registry,
            settings,
            enabled: Arc::new(AtomicBool::new(enabled)),
            port: Arc::new(AtomicU16::new(configured_port)),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    pub fn set_enabled(&self, value: bool) {
        self.enabled.store(value, Ordering::SeqCst);
    }

    pub fn set_port(&self, port: u16) {
        self.port.store(port, Ordering::SeqCst);
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::SeqCst)
    }

    fn bearer_token(&self) -> Option<String> {
        self.settings
            .read()
            .bearer_token_value()
            .map(str::to_string)
    }

    fn authorized(&self, headers: &HeaderMap) -> bool {
        let Some(expected) = self.bearer_token() else {
            return true;
        };
        let presented = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));
        match presented {
            Some(token) => constant_time_eq(token, &expected),
            None => false,
        }
    }
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = (a.len() ^ b.len()) as u8;
    let len = a.len().max(b.len());
    let mut i = 0;
    while i < len {
        let av = if i < a.len() { a[i] } else { 0 };
        let bv = if i < b.len() { b[i] } else { 0 };
        diff |= av ^ bv;
        i += 1;
    }
    diff == 0
}

pub struct McpRuntime {
    pub state: McpState,
    pub addr: SocketAddr,
    shutdown_tx: tokio::sync::watch::Sender<bool>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl McpRuntime {
    pub async fn start(
        manager: Arc<TeamManager>,
        orchestrator: Arc<OrchestratorService>,
        registry: Arc<DelegationRegistry>,
        settings: SharedSettings,
        port: u16,
    ) -> Result<Self> {
        let state = McpState::new(manager, orchestrator, registry, settings);
        let app = build_router(state.clone());
        let listener = TcpListener::bind(("127.0.0.1", port))
            .await
            .with_context(|| format!("failed to bind MCP server on 127.0.0.1:{port}"))?;
        let addr = listener.local_addr()?;
        state.set_port(addr.port());
        let (shutdown_tx, mut shutdown_rx) = tokio::sync::watch::channel(false);
        let task = tokio::spawn(async move {
            let server = axum::serve(listener, app).with_graceful_shutdown(async move {
                let _ = shutdown_rx.changed().await;
            });
            if let Err(err) = server.await {
                tracing::error!(error = %err, "MCP HTTP server stopped with error");
            }
        });
        Ok(Self {
            state,
            addr,
            shutdown_tx,
            task: Some(task),
        })
    }

    pub fn set_enabled(&self, value: bool) {
        self.state.set_enabled(value);
    }

    pub fn is_enabled(&self) -> bool {
        self.state.is_enabled()
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.addr.port())
    }

    pub async fn shutdown(mut self) {
        let _ = self.shutdown_tx.send(true);
        if let Some(task) = self.task.take() {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), task).await;
        }
    }
}

pub fn build_router(state: McpState) -> Router {
    // Deliberately no CORS layer: MCP clients are not browsers, and a
    // permissive CORS policy would let any website call this API.
    Router::new()
        .route("/mcp", post(handle_external).get(handle_sse_stream))
        .route("/mcp/orchestrator/{token}", post(handle_orchestrator))
        .route("/health", get(handle_health))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            guard_local_request,
        ))
        .with_state(state)
}

/// Origins a browser may legitimately send to this local server:
/// the Tauri webview itself and local preview origins on our port.
fn is_allowed_origin(origin: &str, port: u16) -> bool {
    matches!(origin, "tauri://localhost" | "http://tauri.localhost")
        || origin == format!("http://127.0.0.1:{port}")
        || origin == format!("http://localhost:{port}")
}

fn is_allowed_host(host: &str, port: u16) -> bool {
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

fn rpc_forbidden(message: &str) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(error_response(&Value::Null, -32001, message)),
    )
        .into_response()
}

/// DNS-rebinding / browser guard applied before every route except
/// `/health` (which strips its counters when an `Origin` is present;
/// see `handle_health`). Non-browser MCP clients send no `Origin`
/// and a `127.0.0.1:<port>` `Host`, so they pass through.
async fn guard_local_request(State(state): State<McpState>, req: Request, next: Next) -> Response {
    if req.uri().path() == "/health" {
        return next.run(req).await;
    }
    let port = state.port();
    let headers = req.headers();
    if let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) {
        if !is_allowed_origin(origin, port) {
            return rpc_forbidden("origin not allowed");
        }
    }
    if let Some(host) = headers.get("host").and_then(|v| v.to_str().ok()) {
        if !is_allowed_host(host, port) {
            return rpc_forbidden("host not allowed");
        }
    }
    next.run(req).await
}

async fn handle_health(State(state): State<McpState>, headers: HeaderMap) -> Response {
    let settings = state.settings.read();
    // Any browser Origin (or a foreign Host) gets a reduced payload
    // without agent/approval counters.
    let port = state.port();
    let browser_like = headers.contains_key("origin")
        || headers
            .get("host")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|h| !is_allowed_host(h, port));
    if browser_like {
        return Json(json!({
            "status": "ok",
            "mcp_enabled": state.is_enabled(),
            "port": settings.mcp_port,
        }))
        .into_response();
    }
    Json(json!({
        "status": "ok",
        "mcp_enabled": state.is_enabled(),
        "port": settings.mcp_port,
        "active_agents": state.context.manager.active_count(),
        "pending_approvals": state.context.manager.approvals.pending_count(),
    }))
    .into_response()
}

async fn handle_sse_stream(State(state): State<McpState>, headers: HeaderMap) -> Response {
    if !state.authorized(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if !state.is_enabled() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(error_response(
                &Value::Null,
                PAUSED_ERROR_CODE,
                PAUSED_MESSAGE,
            )),
        )
            .into_response();
    }
    let mut events = state.context.manager.subscribe();
    let (tx, rx) = tokio::sync::mpsc::channel::<String>(32);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
        let mut last = std::collections::HashMap::new();
        loop {
            let frame = tokio::select! {
                _=tx.closed()=>break,
                _=interval.tick()=>"event: ping\ndata: {}\n\n".to_string(),
                event=events.recv()=>match event{
                    Ok(event)=>{
                        let Some(agent)=event.agent else {continue};
                        if last.insert(agent.agent_id.clone(),agent.status)==Some(agent.status){continue}
                        let data=json!({
                            "agent_id":agent.agent_id,"team_id":agent.team_id,
                            "status":agent.status.as_str(),"updated_at":agent.updated_at
                        });
                        format!("event: agent_status\ndata: {data}\n\n")
                    },
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_))=>{
                        last.clear();
                        "event: resync\ndata: {}\n\n".to_string()
                    },
                    Err(_)=>break,
                }
            };
            if !state.is_enabled() || !state.authorized(&headers) || tx.send(frame).await.is_err() {
                break;
            }
        }
    });
    let stream = tokio_stream::wrappers::ReceiverStream::new(rx)
        .map(|line| Ok::<Bytes, std::io::Error>(Bytes::from(line)));
    let body = Body::from_stream(stream);
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/event-stream")
        .header("cache-control", "no-cache")
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn handle_external(
    State(state): State<McpState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    handle_rpc(state, headers, body, None).await
}

async fn handle_orchestrator(
    State(state): State<McpState>,
    Path(token): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(context) = state.registry.context_for(&token) else {
        return (
            StatusCode::NOT_FOUND,
            Json(error_response(
                &Value::Null,
                -32011,
                "unknown or expired orchestrator token",
            )),
        )
            .into_response();
    };
    let scope = Scope::Orchestrator {
        token: context.token.clone(),
        team_id: context.team_id.clone(),
        orchestrator_agent_id: context.orchestrator_agent_id.clone(),
    };
    handle_rpc(state, headers, body, Some(scope)).await
}

async fn handle_rpc(
    state: McpState,
    headers: HeaderMap,
    body: Bytes,
    orchestrator_scope: Option<Scope>,
) -> Response {
    let parsed: Result<Value, _> = serde_json::from_slice(&body);
    let request_id = parsed
        .as_ref()
        .ok()
        .and_then(|v| v.get("id").cloned())
        .unwrap_or(Value::Null);

    if !state.is_enabled() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(error_response(
                &request_id,
                PAUSED_ERROR_CODE,
                PAUSED_MESSAGE,
            )),
        )
            .into_response();
    }
    // Bearer auth applies to the external endpoint. Orchestrator
    // requests authenticate via the path token instead.
    if orchestrator_scope.is_none() && !state.authorized(&headers) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(error_response(
                &request_id,
                -32000,
                "missing or invalid Authorization bearer token",
            )),
        )
            .into_response();
    }

    let Ok(value) = parsed else {
        return Json(error_response(
            &Value::Null,
            -32700,
            "parse error: request body is not valid JSON",
        ))
        .into_response();
    };

    // Batch support: process each element, drop notification replies.
    if let Some(items) = value.as_array() {
        let mut replies = Vec::new();
        for item in items {
            if let Some(reply) = process_single(&state, item.clone(), &orchestrator_scope).await {
                replies.push(reply);
            }
        }
        if replies.is_empty() {
            return StatusCode::ACCEPTED.into_response();
        }
        return Json(Value::Array(replies)).into_response();
    }

    match process_single(&state, value, &orchestrator_scope).await {
        Some(reply) => {
            let mut response = Json(reply).into_response();
            // Stateless session ids: mint one on initialize so strict
            // Streamable-HTTP clients can track the session.
            if orchestrator_scope.is_none() {
                if let Ok(session) = HeaderValue::from_str(&uuid::Uuid::now_v7().to_string()) {
                    response.headers_mut().insert("mcp-session-id", session);
                }
            }
            response
        }
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// Returns `None` for notifications (no `id`), `Some` otherwise.
async fn process_single(
    state: &McpState,
    request: Value,
    orchestrator_scope: &Option<Scope>,
) -> Option<Value> {
    let id = request.get("id")?.clone();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or(json!({}));
    let scope = orchestrator_scope.clone().unwrap_or(Scope::External);
    let orchestrator = matches!(scope, Scope::Orchestrator { .. });
    match method {
        "initialize" => {
            let requested = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(success_response(
                &id,
                initialize_result(requested.as_deref()),
            ))
        }
        "ping" => Some(success_response(&id, json!({}))),
        "tools/list" => Some(success_response(
            &id,
            json!({"tools": crate::protocol::tool_definitions(orchestrator)}),
        )),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            match dispatch_tool(&state.context, &scope, &name, &arguments).await {
                Ok(result) => Some(success_response(&id, result)),
                Err(ToolProtocolError { code, message }) => {
                    Some(error_response(&id, code, &message))
                }
            }
        }
        _ => Some(error_response(
            &id,
            -32601,
            &format!("method not found: {method}"),
        )),
    }
}
