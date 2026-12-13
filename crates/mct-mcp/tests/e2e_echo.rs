//! End-to-end Mode A test over real HTTP: an external MCP client
//! creates a team and two parallel echo workers through the MCP
//! tools, waits for them, and reads their results. Uses the free
//! `echo` provider with `--no-session-log`; skipped when no Muse
//! binary is locatable.

use mct_core::{build_core, AppSettings};
use mct_mcp::McpRuntime;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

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

async fn http_post(addr: SocketAddr, path: &str, payload: &Value) -> (u16, Value) {
    let text = serde_json::to_string(payload).unwrap();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nAccept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match tokio::time::timeout(std::time::Duration::from_secs(120), stream.read(&mut buf)).await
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
    (status, body)
}

fn rpc(id: u64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn structured(body: &Value) -> Value {
    body.get("result")
        .and_then(|r| r.get("structuredContent"))
        .cloned()
        .unwrap_or(Value::Null)
}

async fn call_tool(addr: SocketAddr, id: u64, name: &str, arguments: Value) -> Value {
    let (status, body) = http_post(
        addr,
        "/mcp",
        &rpc(
            id,
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        ),
    )
    .await;
    assert_eq!(status, 200, "tools/call {name}: {body}");
    assert_eq!(
        body.get("result").and_then(|r| r.get("isError")),
        Some(&json!(false)),
        "tools/call {name} failed: {body}"
    );
    structured(&body)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mode_a_external_client_runs_echo_workers_over_mcp() {
    if mct_msp::locator::locate_muse_binary(None).is_none() {
        eprintln!("muse binary not found; skipping");
        return;
    }
    init_test_history();
    let (manager, shared, _events) = build_core(AppSettings::default());
    let registry = Arc::new(mct_core::DelegationRegistry::new());
    let orchestrator = Arc::new(mct_core::OrchestratorService::new(
        manager.clone(),
        registry.clone(),
    ));
    let runtime = McpRuntime::start(manager.clone(), orchestrator, registry, shared, 0)
        .await
        .expect("server starts");
    let addr = runtime.addr;
    let workspace = std::env::temp_dir();

    let (status, _) = http_post(
        addr,
        "/mcp",
        &rpc(1, "initialize", json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "e2e", "version": "1"}})),
    )
    .await;
    assert_eq!(status, 200);

    let team = call_tool(
        addr,
        2,
        "mct_create_team",
        json!({"name": "E2E Echo Team", "workspace": workspace.to_string_lossy()}),
    )
    .await;
    let team_id = team
        .get("id")
        .and_then(Value::as_str)
        .expect("team id")
        .to_string();

    let mut agent_ids = Vec::new();
    for i in 0..2 {
        let agent = call_tool(
            addr,
            10 + i,
            "mct_spawn_agent",
            json!({
                "team_id": team_id,
                "prompt": format!("Reply with OK-{i} only."),
                "workspace": workspace.to_string_lossy(),
                "provider": "echo",
                "reasoning_effort": "minimal",
                "no_session_log": true,
                "wait": false,
            }),
        )
        .await;
        let agent_id = agent
            .get("agent_id")
            .and_then(Value::as_str)
            .expect("agent id")
            .to_string();
        agent_ids.push(agent_id);
    }

    let waited = call_tool(
        addr,
        20,
        "mct_wait_agents",
        json!({"agent_ids": agent_ids, "timeout_secs": 120}),
    )
    .await;
    let agents = waited
        .get("agents")
        .and_then(Value::as_array)
        .expect("agents array")
        .clone();
    assert_eq!(agents.len(), 2);
    let list = call_tool(
        addr,
        21,
        "mct_list_agents",
        json!({"team_id":team_id,"status":"completed","limit":1}),
    )
    .await;
    assert_eq!(list["agents"].as_array().unwrap().len(), 1);
    assert!(list["agents"][0].get("output").is_none());
    assert_eq!(list["active"], 0);
    for agent in &agents {
        assert_eq!(
            agent.get("status").and_then(Value::as_str),
            Some("completed"),
            "agent: {agent}"
        );
        let output = agent.get("output").and_then(Value::as_str).unwrap_or("");
        assert!(!output.is_empty(), "echo output streamed: {agent}");
    }

    for (offset, id) in agent_ids.iter().enumerate() {
        let _ = call_tool(
            addr,
            30 + offset as u64,
            "mct_stop_agent",
            json!({"agent_id": id}),
        )
        .await;
    }
    manager.shutdown_all().await;
    runtime.shutdown().await;
}

/// Mode B (AP-15): a delegated orchestrator drives workers through
/// the `/mcp/orchestrator/{token}` scope over real HTTP. The
/// orchestrator itself is simulated — its HTTP calls are made
/// directly, exactly as a delegated Muse session would — while
/// the report channel stands in for the external client that
/// called `mct_delegate_orchestration` and awaits the result.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mode_b_orchestrator_scope_drives_echo_worker_over_http() {
    if mct_msp::locator::locate_muse_binary(None).is_none() {
        eprintln!("muse binary not found; skipping");
        return;
    }
    init_test_history();
    let (manager, shared, _events) = build_core(AppSettings::default());
    let registry = Arc::new(mct_core::DelegationRegistry::new());
    let orchestrator = Arc::new(mct_core::OrchestratorService::new(
        manager.clone(),
        registry.clone(),
    ));
    let runtime = McpRuntime::start(manager.clone(), orchestrator, registry.clone(), shared, 0)
        .await
        .expect("server starts");
    let addr = runtime.addr;
    let workspace = std::env::temp_dir();

    // External client: initialize + create the team.
    let (status, _) = http_post(
        addr,
        "/mcp",
        &rpc(1, "initialize", json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "e2e-mode-b", "version": "1"}})),
    )
    .await;
    assert_eq!(status, 200);
    let team = call_tool(
        addr,
        2,
        "mct_create_team",
        json!({"name": "Mode B Team", "workspace": workspace.to_string_lossy()}),
    )
    .await;
    let team_id = team
        .get("id")
        .and_then(Value::as_str)
        .expect("team id")
        .to_string();

    // Register the delegation (simulated orchestrator session) with
    // max_workers = 1 and a report channel back to the external client.
    let (report_tx, report_rx) =
        tokio::sync::oneshot::channel::<mct_core::orchestrator::OrchestrationReport>();
    registry.register(
        mct_core::orchestrator::DelegationContext {
            token: "mode-b-token".to_string(),
            team_id: team_id.clone(),
            orchestrator_agent_id: "orchestrator-mode-b".to_string(),
            workspace: workspace.clone(),
            max_workers: 1,
        },
        report_tx,
    );
    let orch_path = "/mcp/orchestrator/mode-b-token";

    let call_orch = |id: u64, name: &'static str, arguments: Value| {
        let path = orch_path.to_string();
        async move {
            let (status, body) = http_post(
                addr,
                &path,
                &rpc(
                    id,
                    "tools/call",
                    json!({"name": name, "arguments": arguments}),
                ),
            )
            .await;
            assert_eq!(status, 200, "orchestrator tools/call {name}: {body}");
            body
        }
    };

    // Recursion guard: delegate is not callable from orchestrator scope.
    let recursive = call_orch(3, "mct_delegate_orchestration", json!({"goal": "loop"})).await;
    assert_eq!(recursive["error"]["code"], json!(-32602), "{recursive}");

    // Spawn the single allowed worker.
    let spawned = call_orch(
        4,
        "mct_spawn_agent",
        json!({
            "team_id": team_id,
            "prompt": "Reply with B-OK only.",
            "workspace": workspace.to_string_lossy(),
            "provider": "echo",
            "reasoning_effort": "minimal",
            "no_session_log": true,
            "wait": false,
        }),
    )
    .await;
    assert_eq!(
        spawned.get("result").and_then(|r| r.get("isError")),
        Some(&json!(false)),
        "spawn failed: {spawned}"
    );
    let worker_id = structured(&spawned)
        .get("agent_id")
        .and_then(Value::as_str)
        .expect("worker id")
        .to_string();

    // max_workers = 1: a second concurrent spawn must be rejected.
    let second = call_orch(
        5,
        "mct_spawn_agent",
        json!({
            "team_id": team_id,
            "prompt": "Reply with B2-OK only.",
            "workspace": workspace.to_string_lossy(),
            "provider": "echo",
            "reasoning_effort": "minimal",
            "no_session_log": true,
            "wait": false,
        }),
    )
    .await;
    assert_eq!(
        second.get("result").and_then(|r| r.get("isError")),
        Some(&json!(true)),
        "second spawn must hit max_workers: {second}"
    );

    // Wait for the worker and check its echo output.
    let waited = call_orch(
        6,
        "mct_wait_agents",
        json!({"agent_ids": [worker_id.clone()], "timeout_secs": 120}),
    )
    .await;
    let agents = structured(&waited)
        .get("agents")
        .and_then(Value::as_array)
        .expect("agents array")
        .clone();
    assert_eq!(agents.len(), 1);
    assert_eq!(
        agents[0].get("status").and_then(Value::as_str),
        Some("completed"),
        "worker: {agents:?}"
    );
    let output = agents[0]
        .get("output")
        .and_then(Value::as_str)
        .unwrap_or("");
    assert!(output.contains("B-OK"), "echo output streamed: {output}");

    // Complete the orchestration; the report must reach the
    // external client (the oneshot receiver held by this test).
    let completed = call_orch(
        7,
        "mct_complete_orchestration",
        json!({"summary": "Mode B delegation finished", "success": true}),
    )
    .await;
    assert_eq!(
        completed.get("result").and_then(|r| r.get("isError")),
        Some(&json!(false)),
        "complete failed: {completed}"
    );
    let report = tokio::time::timeout(std::time::Duration::from_secs(10), report_rx)
        .await
        .expect("report arrives in time")
        .expect("report channel open");
    assert_eq!(report.summary, "Mode B delegation finished");
    assert!(report.success);
    assert!(
        report.workers.contains(&worker_id),
        "workers: {:?}",
        report.workers
    );

    manager.shutdown_all().await;
    runtime.shutdown().await;
}
