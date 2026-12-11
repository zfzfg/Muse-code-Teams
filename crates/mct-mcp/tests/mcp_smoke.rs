//! HTTP smoke tests for the Streamable-HTTP MCP server: initialize,
//! tools/list, tools/call, master ON/OFF gate, bearer auth and the
//! orchestrator recursion guard. Uses a minimal raw HTTP client so
//! no extra dev-dependencies are needed.

use mct_core::orchestrator::{DelegationContext, OrchestrationReport};
use mct_core::{build_core, AppSettings};
use mct_mcp::McpRuntime;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct HttpResponse {
    status: u16,
    body: Value,
}

async fn http_post(
    addr: SocketAddr,
    path: &str,
    payload: &Value,
    authorization: Option<&str>,
) -> HttpResponse {
    let text = serde_json::to_string(payload).unwrap();
    let mut request = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n",
        text.len()
    );
    if let Some(token) = authorization {
        request.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(&text);

    let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match tokio::time::timeout(std::time::Duration::from_secs(10), stream.read(&mut buf)).await
        {
            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
            Ok(Ok(n)) => raw.extend_from_slice(&buf[..n]),
        }
    }
    let text = String::from_utf8_lossy(&raw);
    let status: u16 = text
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body_text = text
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or("")
        .trim()
        .to_string();
    let body =
        serde_json::from_str::<Value>(&body_text).unwrap_or_else(|_| json!({"_raw": body_text}));
    HttpResponse { status, body }
}

/// Raw HTTP request with full control over Host/Origin headers.
async fn http_raw(
    addr: SocketAddr,
    method: &str,
    path: &str,
    payload: Option<&Value>,
    headers: &[(&str, &str)],
) -> HttpResponse {
    let text = payload
        .map(|p| serde_json::to_string(p).unwrap())
        .unwrap_or_default();
    let mut request = format!("{method} {path} HTTP/1.1\r\n");
    let mut has_host = false;
    for (name, value) in headers {
        if name.eq_ignore_ascii_case("host") {
            has_host = true;
        }
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    if !has_host {
        request.push_str(&format!("Host: {addr}\r\n"));
    }
    if payload.is_some() {
        request.push_str(&format!(
            "Content-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n",
            text.len()
        ));
    }
    request.push_str("Connection: close\r\n\r\n");
    request.push_str(&text);

    let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match tokio::time::timeout(std::time::Duration::from_secs(10), stream.read(&mut buf)).await
        {
            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
            Ok(Ok(n)) => raw.extend_from_slice(&buf[..n]),
        }
    }
    let text = String::from_utf8_lossy(&raw);
    let status: u16 = text
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body_text = text
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or("")
        .trim()
        .to_string();
    let body =
        serde_json::from_str::<Value>(&body_text).unwrap_or_else(|_| json!({"_raw": body_text}));
    HttpResponse { status, body }
}

fn init_test_history() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let path = std::env::temp_dir().join(format!(
            "mct-history-test-{}-{}.jsonl",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_file(&path);
        std::env::set_var("MCT_HISTORY_PATH", &path);
    });
}

fn rpc(id: u64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn tool_names(list_body: &Value) -> Vec<String> {
    list_body
        .get("result")
        .and_then(|r| r.get("tools"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|t| t.get("name").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mcp_external_scope_gate_auth_and_tools() {
    let settings = AppSettings::default();
    init_test_history();
    let (manager, shared, _events) = build_core(settings);
    let registry = Arc::new(mct_core::DelegationRegistry::new());
    let orchestrator = Arc::new(mct_core::OrchestratorService::new(
        manager.clone(),
        registry.clone(),
    ));
    let runtime = McpRuntime::start(
        manager.clone(),
        orchestrator,
        registry.clone(),
        shared.clone(),
        0,
    )
    .await
    .expect("server starts");
    let addr = runtime.addr;

    // Health endpoint.
    let health = http_post(addr, "/health", &json!({}), None).await;
    // GET /health via POST helper returns 405; use it only for initialize flows below.
    let _ = health;

    // initialize + tools/list (external scope).
    let init = http_post(
        addr,
        "/mcp",
        &rpc(1, "initialize", json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "1"}})),
        None,
    )
    .await;
    assert_eq!(init.status, 200, "initialize: {}", init.body);
    assert_eq!(
        init.body["result"]["protocolVersion"].as_str(),
        Some("2025-03-26")
    );

    let list = http_post(addr, "/mcp", &rpc(2, "tools/list", json!({})), None).await;
    let names = tool_names(&list.body);
    assert!(
        names.contains(&"mct_spawn_agent".to_string()),
        "tools: {names:?}"
    );
    assert!(names.contains(&"mct_delegate_orchestration".to_string()));
    assert!(!names.contains(&"mct_complete_orchestration".to_string()));

    // tools/call mct_list_agents on an empty manager.
    let call = http_post(
        addr,
        "/mcp",
        &rpc(
            3,
            "tools/call",
            json!({"name": "mct_list_agents", "arguments": {}}),
        ),
        None,
    )
    .await;
    assert_eq!(call.status, 200);
    assert_eq!(
        call.body["result"]["isError"],
        json!(false),
        "{}",
        call.body
    );
    assert!(call.body["result"]["structuredContent"]["agents"]
        .as_array()
        .map(|a| a.is_empty())
        .unwrap_or(false));

    // Master gate OFF: deterministic -32000 / 503, socket stays open.
    runtime.set_enabled(false);
    let paused = http_post(addr, "/mcp", &rpc(4, "initialize", json!({})), None).await;
    assert_eq!(paused.status, 503, "paused: {}", paused.body);
    assert_eq!(paused.body["error"]["code"], json!(-32000));
    assert!(paused.body["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .contains("paused"));

    // Gate back ON without restarting the server or the client.
    runtime.set_enabled(true);
    let back = http_post(addr, "/mcp", &rpc(5, "tools/list", json!({})), None).await;
    assert_eq!(back.status, 200, "after re-enable: {}", back.body);

    // Bearer auth: enable a token in shared settings + runtime gate stays on.
    {
        let mut guard = shared.write();
        guard.bearer_token = Some("smoke-secret".to_string());
    }
    let denied = http_post(addr, "/mcp", &rpc(6, "tools/list", json!({})), None).await;
    assert_eq!(
        denied.status, 401,
        "no token must be rejected: {}",
        denied.body
    );
    let allowed = http_post(
        addr,
        "/mcp",
        &rpc(7, "tools/list", json!({})),
        Some("smoke-secret"),
    )
    .await;
    assert_eq!(allowed.status, 200, "with token: {}", allowed.body);

    // Browser guard: a foreign Origin is rejected even with a valid
    // token (DNS-rebinding / drive-by website protection).
    let evil_origin = http_raw(
        addr,
        "POST",
        "/mcp",
        Some(&rpc(8, "tools/list", json!({}))),
        &[
            ("Origin", "https://evil.example"),
            ("Authorization", "Bearer smoke-secret"),
        ],
    )
    .await;
    assert_eq!(evil_origin.status, 403, "evil origin: {}", evil_origin.body);
    assert_eq!(evil_origin.body["error"]["code"], json!(-32001));

    // A foreign Host header is rejected as well.
    let evil_host = http_raw(
        addr,
        "POST",
        "/mcp",
        Some(&rpc(9, "tools/list", json!({}))),
        &[
            ("Host", "evil.example:47821"),
            ("Authorization", "Bearer smoke-secret"),
        ],
    )
    .await;
    assert_eq!(evil_host.status, 403, "evil host: {}", evil_host.body);
    assert_eq!(evil_host.body["error"]["code"], json!(-32001));

    // No Origin + valid token -> 200 (covered by `allowed` above, but
    // assert explicitly through the raw helper).
    let no_origin = http_raw(
        addr,
        "POST",
        "/mcp",
        Some(&rpc(10, "tools/list", json!({}))),
        &[("Authorization", "Bearer smoke-secret")],
    )
    .await;
    assert_eq!(no_origin.status, 200, "no origin: {}", no_origin.body);

    // /health with a browser Origin answers without counters.
    let health_browser = http_raw(
        addr,
        "GET",
        "/health",
        None,
        &[("Origin", "https://evil.example")],
    )
    .await;
    assert_eq!(
        health_browser.status, 200,
        "health: {}",
        health_browser.body
    );
    assert!(health_browser.body.get("active_agents").is_none());
    assert!(health_browser.body.get("pending_approvals").is_none());
    // /health without Origin keeps the full payload.
    let health_local = http_raw(addr, "GET", "/health", None, &[]).await;
    assert_eq!(health_local.status, 200, "health: {}", health_local.body);
    assert!(health_local.body.get("active_agents").is_some());

    {
        let mut guard = shared.write();
        guard.bearer_token = None;
    }

    runtime.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mcp_orchestrator_scope_recursion_guard_and_complete() {
    init_test_history();
    let (manager, shared, _events) = build_core(AppSettings::default());
    let registry = Arc::new(mct_core::DelegationRegistry::new());
    let orchestrator = Arc::new(mct_core::OrchestratorService::new(
        manager.clone(),
        registry.clone(),
    ));
    let runtime = McpRuntime::start(manager, orchestrator, registry.clone(), shared, 0)
        .await
        .expect("server starts");
    let addr = runtime.addr;

    let (report_tx, report_rx) = tokio::sync::oneshot::channel::<OrchestrationReport>();
    registry.register(
        DelegationContext {
            token: "test-token-123".to_string(),
            team_id: "team-smoke".to_string(),
            orchestrator_agent_id: "orchestrator-smoke".to_string(),
            workspace: std::env::temp_dir(),
            max_workers: 2,
        },
        report_tx,
    );
    let base = "/mcp/orchestrator/test-token-123";

    let list = http_post(addr, base, &rpc(1, "tools/list", json!({})), None).await;
    let names = tool_names(&list.body);
    assert!(
        names.contains(&"mct_complete_orchestration".to_string()),
        "tools: {names:?}"
    );
    assert!(
        !names.contains(&"mct_delegate_orchestration".to_string()),
        "recursion guard: delegate must not be listed in orchestrator scope"
    );

    // Recursive delegation attempt -> JSON-RPC protocol error.
    let recursive = http_post(
        addr,
        base,
        &rpc(
            2,
            "tools/call",
            json!({"name": "mct_delegate_orchestration", "arguments": {"goal": "loop"}}),
        ),
        None,
    )
    .await;
    assert_eq!(recursive.status, 200, "{}", recursive.body);
    assert_eq!(
        recursive.body["error"]["code"],
        json!(-32602),
        "{}",
        recursive.body
    );

    // Unknown token -> 404.
    let unknown = http_post(
        addr,
        "/mcp/orchestrator/nope",
        &rpc(3, "tools/list", json!({})),
        None,
    )
    .await;
    assert_eq!(unknown.status, 404, "{}", unknown.body);

    // mct_complete_orchestration delivers the structured report.
    let complete = http_post(
        addr,
        base,
        &rpc(4, "tools/call", json!({"name": "mct_complete_orchestration", "arguments": {"summary": "all workers done", "success": true}})),
        None,
    )
    .await;
    assert_eq!(complete.status, 200, "{}", complete.body);
    assert_eq!(
        complete.body["result"]["isError"],
        json!(false),
        "{}",
        complete.body
    );
    let report = report_rx
        .await
        .expect("report delivered to registry channel");
    assert_eq!(report.summary, "all workers done");
    assert!(report.success);

    runtime.shutdown().await;
}
