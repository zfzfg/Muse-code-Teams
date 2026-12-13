//! Line-delimited JSON-RPC 2.0 MSP client over `muse serve` stdio.
//!
//! One connection owns one host process. Server-initiated requests
//! (`approval/request`, `userInput/request`) are answered immediately
//! with the `{}` presentation receipt and forwarded to the embedding
//! application, which later answers with `approval/decide` /
//! `userInput/answer` commands.

use crate::locator;
use crate::process::{spawn_muse, JobHandle, SpawnConfig, SpawnEnv};
use crate::protocol::{canonical_workspace, new_uuid_v7, parse_model_list, ModelEntry};
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{broadcast, mpsc, oneshot};

pub const SESSION_IN_USE_CODE: i64 = -32021;
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const SHUTDOWN_STDIN_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MSP error {}: {}", self.code, self.message)
    }
}

impl std::error::Error for RpcError {}

/// A server-initiated request forwarded to the application after the
/// presentation receipt has already been sent.
#[derive(Debug, Clone)]
pub struct ServerRequest {
    pub id: Value,
    pub method: String,
    pub params: Value,
}

/// Notification envelope broadcast to subscribers.
#[derive(Debug, Clone)]
pub struct MspNotification {
    pub method: String,
    pub params: Value,
}

#[derive(Debug, Clone)]
pub struct InitializeInfo {
    pub schema_version: i64,
    pub granted_capabilities: Vec<String>,
    pub raw: Value,
}

#[derive(Debug, Clone)]
pub struct ConnectConfig {
    pub binary: PathBuf,
    pub serve_args: Vec<String>,
    pub cwd: PathBuf,
    pub request_session_mcp: bool,
    pub client_name: String,
    pub client_version: String,
}

impl ConnectConfig {
    pub fn for_binary(binary: PathBuf, cwd: PathBuf, serve_args: Vec<String>) -> Self {
        Self {
            binary,
            serve_args,
            cwd,
            request_session_mcp: false,
            client_name: "muse_code_teams".to_string(),
            client_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    pub fn with_session_mcp(mut self) -> Self {
        self.request_session_mcp = true;
        self
    }
}

struct Inner {
    writer: tokio::sync::Mutex<Option<tokio::process::ChildStdin>>,
    pending: Mutex<HashMap<i64, oneshot::Sender<Result<Value, RpcError>>>>,
    next_id: AtomicI64,
    notifications: broadcast::Sender<MspNotification>,
    server_requests: mpsc::UnboundedSender<ServerRequest>,
    shutdown_lock: tokio::sync::Mutex<()>,
    child: tokio::sync::Mutex<tokio::process::Child>,
    job: Mutex<Option<JobHandle>>,
    closed: std::sync::atomic::AtomicBool,
}

pub struct MspConnection {
    inner: Arc<Inner>,
    server_request_receiver: Mutex<Option<mpsc::UnboundedReceiver<ServerRequest>>>,
    request_session_mcp: bool,
    pub pid: Option<u32>,
    stderr_tail: Arc<Mutex<String>>,
}

impl MspConnection {
    /// Spawn the host and start the stdio reader/writer tasks.
    pub fn connect(config: ConnectConfig) -> Result<Arc<Self>> {
        let spawn = spawn_muse(&SpawnConfig {
            binary: config.binary.clone(),
            args: config.serve_args.clone(),
            cwd: crate::protocol::normal_path(&config.cwd),
            env: SpawnEnv::muse_defaults(),
        })?;
        let pid = spawn.pid;
        let (notify_tx, _notify_rx) = broadcast::channel::<MspNotification>(1024);
        let (req_tx, req_rx) = mpsc::unbounded_channel::<ServerRequest>();
        let stderr_tail = Arc::new(Mutex::new(String::new()));

        let inner = Arc::new(Inner {
            writer: tokio::sync::Mutex::new(Some(spawn.stdin)),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicI64::new(1),
            notifications: notify_tx,
            server_requests: req_tx,
            shutdown_lock: tokio::sync::Mutex::new(()),
            child: tokio::sync::Mutex::new(spawn.child),
            job: Mutex::new(spawn.job),
            closed: std::sync::atomic::AtomicBool::new(false),
        });

        let reader_inner = inner.clone();
        tokio::spawn(async move {
            run_reader(reader_inner, spawn.stdout).await;
        });

        let tail = stderr_tail.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(spawn.stderr);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let mut guard = tail.lock().unwrap();
                        guard.push_str(&line);
                        let excess = guard.len().saturating_sub(16 * 1024);
                        if excess > 0 {
                            guard.drain(..excess);
                        }
                    }
                }
            }
        });

        Ok(Arc::new(Self {
            inner,
            server_request_receiver: Mutex::new(Some(req_rx)),
            request_session_mcp: config.request_session_mcp,
            pid,
            stderr_tail,
        }))
    }

    pub fn wants_session_mcp(&self) -> bool {
        self.request_session_mcp
    }

    /// Take ownership of the server-request stream (once).
    pub fn take_server_requests(&self) -> Option<mpsc::UnboundedReceiver<ServerRequest>> {
        self.server_request_receiver.lock().unwrap().take()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<MspNotification> {
        self.inner.notifications.subscribe()
    }

    pub fn stderr_tail(&self) -> String {
        self.stderr_tail.lock().unwrap().clone()
    }

    pub fn is_closed(&self) -> bool {
        self.inner.closed.load(Ordering::SeqCst)
    }

    async fn write_line(&self, value: &Value) -> Result<()> {
        let mut line = serde_json::to_string(value)?;
        line.push('\n');
        let mut writer = self.inner.writer.lock().await;
        let stdin = writer.as_mut().context("MSP host stdin is closed")?;
        stdin
            .write_all(line.as_bytes())
            .await
            .context("failed to write to muse serve stdin")?;
        stdin
            .flush()
            .await
            .context("failed to flush muse serve stdin")?;
        Ok(())
    }

    fn next_request_id(&self) -> i64 {
        self.inner.next_id.fetch_add(1, Ordering::SeqCst)
    }

    /// Send a JSON-RPC request and await its result.
    pub async fn request(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        self.request_with_timeout(method, params, DEFAULT_REQUEST_TIMEOUT)
            .await
    }

    pub async fn request_with_timeout(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, RpcError> {
        let id = self.next_request_id();
        let (tx, rx) = oneshot::channel();
        self.inner.pending.lock().unwrap().insert(id, tx);
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        if let Err(err) = self.write_line(&message).await {
            self.inner.pending.lock().unwrap().remove(&id);
            return Err(RpcError {
                code: -32000,
                message: err.to_string(),
                data: None,
            });
        }
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(RpcError {
                code: -32000,
                message: "MSP connection closed while awaiting response".to_string(),
                data: None,
            }),
            Err(_) => {
                self.inner.pending.lock().unwrap().remove(&id);
                Err(RpcError {
                    code: -32000,
                    message: format!("MSP request {method} timed out after {timeout:?}"),
                    data: None,
                })
            }
        }
    }

    pub async fn notify(&self, method: &str, params: Value) -> Result<()> {
        self.write_line(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
            .await
    }

    /// `initialize` handshake; verifies `schema.version == 1`, then
    /// sends the `initialized` notification.
    pub async fn initialize(&self) -> Result<InitializeInfo> {
        self.initialize_with(self.wants_session_mcp()).await
    }

    pub async fn initialize_with(&self, request_session_mcp: bool) -> Result<InitializeInfo> {
        let requested: Vec<&str> = if request_session_mcp {
            vec!["sessionMcp"]
        } else {
            vec![]
        };
        let params = json!({
            "clientInfo": {"name": "muse_code_teams", "title": "Muse-Code-Teams", "version": env!("CARGO_PKG_VERSION")},
            "capabilities": {"requestedCapabilities": requested, "experimentalApi": false}
        });
        let result = self
            .request("initialize", params)
            .await
            .context("MSP initialize failed")?;
        let version = result
            .get("schema")
            .and_then(|s| s.get("version"))
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        anyhow::ensure!(
            version == 1,
            "unsupported MSP schema version {version} (expected 1)"
        );
        let granted = result
            .get("grantedCapabilities")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        self.notify("initialized", json!({}))
            .await
            .context("failed to send initialized notification")?;
        Ok(InitializeInfo {
            schema_version: version,
            granted_capabilities: granted,
            raw: result,
        })
    }

    /// `model/list {}` -> parsed catalog entries.
    pub async fn model_list(&self) -> Result<Vec<ModelEntry>> {
        let result = self
            .request("model/list", json!({}))
            .await
            .context("model/list failed")?;
        Ok(parse_model_list(&result))
    }

    pub async fn session_resume(&self, id: &str, approval: &str, profile: &str) -> Result<Value> {
        let snapshot=self.request("session/resume",json!({
            "commandId":new_uuid_v7(),"sessionId":id,"excludeItems":true,"permissionProfile":profile
        })).await.context("session/resume failed")?;
        self.request(
            "session/setApprovalMode",
            json!({
                "commandId":new_uuid_v7(),"sessionId":id,"mode":approval
            }),
        )
        .await
        .context("setting resumed approval mode failed")?;
        Ok(snapshot)
    }

    /// `session/start` with canonical verbatim workspace roots.
    /// `extra` merges additional params (config, modelId, ...).
    /// Retries transient `sessionInUse` (-32021) for up to 10s with a
    /// fresh `commandId` every 300ms.
    pub async fn session_start(
        &self,
        session_id: &str,
        workspace: &std::path::Path,
        approval_mode: &str,
        permission_profile: Option<&str>,
        extra: Value,
    ) -> Result<Value> {
        let root = canonical_workspace(workspace);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            let mut params = json!({
                "commandId": new_uuid_v7(),
                "sessionId": session_id,
                "workspaceRoot": root,
                "workspaceRoots": [root],
                "approvalMode": approval_mode,
            });
            if let Some(profile) = permission_profile {
                params["permissionProfile"] = json!(profile);
            }
            if let Value::Object(extra_map) = extra.clone() {
                if let Value::Object(params_map) = &mut params {
                    for (k, v) in extra_map {
                        params_map.insert(k, v);
                    }
                }
            }
            match self.request("session/start", params).await {
                Ok(result) => return Ok(result),
                Err(err)
                    if err.code == SESSION_IN_USE_CODE && std::time::Instant::now() < deadline =>
                {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    continue;
                }
                Err(err) => return Err(anyhow::Error::new(err).context("session/start failed")),
            }
        }
    }

    /// `turn/start`; returns `(turnId, raw result)`.
    /// Verifies the admitted `turnId` equals the minted `commandId`.
    pub async fn turn_start(
        &self,
        session_id: &str,
        text: &str,
        reasoning_effort: Option<&str>,
        developer_prefix: Option<&str>,
    ) -> Result<(String, Value)> {
        let command_id = new_uuid_v7();
        let mut parts: Vec<Value> = Vec::new();
        if let Some(prefix) = developer_prefix.filter(|s| !s.trim().is_empty()) {
            parts.push(json!({"type": "text", "text": prefix}));
        }
        parts.push(json!({"type": "text", "text": text}));
        let mut params = json!({
            "commandId": command_id,
            "sessionId": session_id,
            "input": parts,
            "ifBusy": "queue",
        });
        if let Some(effort) = reasoning_effort {
            params["reasoningEffort"] = json!(effort);
        }
        let result = self
            .request("turn/start", params)
            .await
            .context("turn/start failed")?;
        let turn_id = result
            .get("turnId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        anyhow::ensure!(
            turn_id == command_id,
            "turn/start admitted unexpected turnId {turn_id} (expected {command_id})"
        );
        Ok((turn_id, result))
    }

    pub async fn turn_steer(
        &self,
        session_id: &str,
        expected_turn_id: &str,
        text: &str,
    ) -> Result<Value> {
        let params = json!({
            "commandId": new_uuid_v7(),
            "sessionId": session_id,
            "expectedTurnId": expected_turn_id,
            "input": [{"type": "text", "text": text}],
        });
        self.request("turn/steer", params)
            .await
            .context("turn/steer failed")
    }

    pub async fn turn_interrupt(&self, session_id: &str, turn_id: Option<&str>) -> Result<Value> {
        let mut params = json!({
            "commandId": new_uuid_v7(),
            "sessionId": session_id,
        });
        if let Some(tid) = turn_id {
            params["turnId"] = json!(tid);
        }
        self.request("turn/interrupt", params)
            .await
            .context("turn/interrupt failed")
    }

    pub async fn approval_decide(
        &self,
        session_id: &str,
        approval_id: &str,
        requirement_id: &Value,
        choice_id: &str,
        feedback: Option<&str>,
    ) -> Result<Value> {
        let mut params = json!({
            "commandId": new_uuid_v7(),
            "sessionId": session_id,
            "approvalId": approval_id,
            "requirementId": requirement_id,
            "choiceId": choice_id,
        });
        if let Some(text) = feedback.filter(|s| !s.trim().is_empty()) {
            params["feedback"] = json!(text);
        }
        self.request("approval/decide", params)
            .await
            .context("approval/decide failed")
    }

    pub async fn user_input_answer(
        &self,
        session_id: &str,
        user_input_id: &str,
        answers: Value,
    ) -> Result<Value> {
        let params = json!({
            "commandId": new_uuid_v7(),
            "sessionId": session_id,
            "userInputId": user_input_id,
            "answers": answers,
        });
        self.request("userInput/answer", params)
            .await
            .context("userInput/answer failed")
    }

    pub async fn set_model(&self, session_id: &str, selection: Value) -> Result<Value> {
        let params = json!({
            "commandId": new_uuid_v7(),
            "sessionId": session_id,
            "model": selection,
        });
        self.request("session/setModel", params)
            .await
            .context("session/setModel failed")
    }

    pub async fn set_reasoning_effort(&self, session_id: &str, effort: &str) -> Result<Value> {
        let params = json!({
            "commandId": new_uuid_v7(),
            "sessionId": session_id,
            "reasoningEffort": effort,
        });
        self.request("session/setReasoningEffort", params)
            .await
            .context("session/setReasoningEffort failed")
    }

    pub async fn set_approval_mode(&self, session_id: &str, mode: &str) -> Result<Value> {
        let params = json!({
            "commandId": new_uuid_v7(),
            "sessionId": session_id,
            "mode": mode,
        });
        self.request("session/setApprovalMode", params)
            .await
            .context("session/setApprovalMode failed")
    }

    /// Ordered shutdown: close stdin, wait up to 5s for a clean exit
    /// (`stdin_closed`), then drop the Job Object handle which kills
    /// the remaining process tree, and reap the child.
    pub async fn shutdown(&self) {
        let _guard = self.inner.shutdown_lock.lock().await;
        {
            let mut writer = self.inner.writer.lock().await;
            if let Some(mut stdin) = writer.take() {
                let _ = stdin.shutdown().await;
            }
        }
        let mut child = self.inner.child.lock().await;
        #[cfg(unix)]
        let group = child.id();
        let exited = matches!(
            tokio::time::timeout(SHUTDOWN_STDIN_TIMEOUT, child.wait()).await,
            Ok(Ok(_))
        );
        #[cfg(unix)]
        if let Some(pid) = group {
            // The group belongs to this host, even if its wrapper exited first.
            unsafe {
                libc::killpg(pid as i32, libc::SIGKILL);
            }
        }
        self.inner.job.lock().unwrap().take();
        if !exited {
            let _ = child.kill().await;
        }
    }

    /// Includes hosts still being reaped. Polling must not reap a Unix
    /// group leader before shutdown has saved its process group ID.
    pub fn shutdown_complete(&self) -> bool {
        self.inner.child.try_lock().is_ok_and(|c| c.id().is_none())
    }

    pub fn try_wait_exited(&self) -> bool {
        self.inner
            .child
            .try_lock()
            .is_ok_and(|mut c| matches!(c.try_wait(), Ok(Some(_))))
    }
}

async fn write_response(
    writer: &tokio::sync::Mutex<Option<tokio::process::ChildStdin>>,
    value: &Value,
) -> Result<()> {
    let mut line = serde_json::to_string(value)?;
    line.push('\n');
    let mut guard = writer.lock().await;
    if let Some(stdin) = guard.as_mut() {
        stdin.write_all(line.as_bytes()).await?;
        stdin.flush().await?;
    }
    Ok(())
}

async fn run_reader(inner: Arc<Inner>, stdout: tokio::process::ChildStdout) {
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
                    tracing::warn!(line = %trimmed.chars().take(200).collect::<String>(), "ignoring non-JSON line from muse serve");
                    continue;
                };
                let has_id = value.get("id").cloned();
                let method = value
                    .get("method")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if let (Some(id), Some(method_name)) = (&has_id, &method) {
                    // Server-initiated request: receipt immediately.
                    let receipt = json!({"jsonrpc": "2.0", "id": id, "result": {}});
                    let _ = write_response(&inner.writer, &receipt).await;
                    let _ = inner.server_requests.send(ServerRequest {
                        id: id.clone(),
                        method: method_name.clone(),
                        params: value.get("params").cloned().unwrap_or(Value::Null),
                    });
                    continue;
                }
                if let Some(id_value) = &has_id {
                    if let Some(id) = id_value.as_i64() {
                        let sender = inner.pending.lock().unwrap().remove(&id);
                        if let Some(sender) = sender {
                            let result = if let Some(err) = value.get("error") {
                                Err(RpcError {
                                    code: err.get("code").and_then(Value::as_i64).unwrap_or(-32000),
                                    message: err
                                        .get("message")
                                        .and_then(Value::as_str)
                                        .unwrap_or("unknown MSP error")
                                        .to_string(),
                                    data: err.get("data").cloned(),
                                })
                            } else {
                                Ok(value.get("result").cloned().unwrap_or(Value::Null))
                            };
                            let _ = sender.send(result);
                        }
                        continue;
                    }
                }
                if let Some(method_name) = method {
                    let _ = inner.notifications.send(MspNotification {
                        method: method_name,
                        params: value.get("params").cloned().unwrap_or(Value::Null),
                    });
                }
            }
        }
    }
    inner.closed.store(true, Ordering::SeqCst);
    let _ = inner.notifications.send(MspNotification {
        method: "mct/hostExited".into(),
        params: Value::Null,
    });
    let mut pending = inner.pending.lock().unwrap();
    for (_, sender) in pending.drain() {
        let _ = sender.send(Err(RpcError {
            code: -32000,
            message: "MSP host exited".to_string(),
            data: None,
        }));
    }
}

/// Convenience: resolve the binary and connect with the given serve args.
pub fn connect_default(
    configured_path: Option<&str>,
    serve_args: Vec<String>,
    cwd: PathBuf,
    request_session_mcp: bool,
) -> Result<Arc<MspConnection>> {
    let binary = locator::resolve_muse_binary(configured_path)?;
    let mut config = ConnectConfig::for_binary(binary, cwd, serve_args);
    if request_session_mcp {
        config = config.with_session_mcp();
    }
    MspConnection::connect(config)
}
