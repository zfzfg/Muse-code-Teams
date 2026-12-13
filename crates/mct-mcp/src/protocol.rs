//! MCP JSON-RPC shapes (Streamable HTTP, protocol 2025-03-26).

use serde_json::{json, Value};

pub const PROTOCOL_VERSION: &str = "2025-03-26";
pub const SERVER_NAME: &str = "muse-code-teams";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// JSON-RPC error code used by the master ON/OFF gate.
pub const PAUSED_ERROR_CODE: i64 = -32000;
pub const PAUSED_MESSAGE: &str = "Muse-Code-Teams MCP server is currently paused by the user";

pub fn success_response(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

pub fn error_response(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

pub fn initialize_result(requested_protocol: Option<&str>) -> Value {
    let version = requested_protocol
        .filter(|v| !v.is_empty())
        .unwrap_or(PROTOCOL_VERSION);
    json!({
        "protocolVersion": version,
        "capabilities": {"tools": {"listChanged": false}},
        "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
    })
}

/// Standard successful tool result carrying JSON as text content plus
/// structured content for newer clients.
pub fn tool_ok(value: &Value) -> Value {
    let text = serde_json::to_string(value).unwrap_or_else(|_| value.to_string());
    json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": value,
        "isError": false,
    })
}

/// Tool-level failure (MCP convention: `isError: true`, not RPC error).
pub fn tool_err(message: &str) -> Value {
    json!({
        "content": [{"type": "text", "text": message}],
        "isError": true,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    External,
    Orchestrator {
        token: String,
        team_id: String,
        orchestrator_agent_id: String,
    },
}

impl Scope {
    pub fn audit_source(&self) -> &'static str {
        match self {
            Scope::External => "external",
            Scope::Orchestrator { .. } => "orchestrator",
        }
    }

    pub fn allows(&self, tool: &str) -> bool {
        match self {
            Scope::External => tool != "mct_complete_orchestration",
            // Recursion guard: a delegated orchestrator may use every
            // worker tool (including mct_list_models) but must never
            // delegate again.
            Scope::Orchestrator { .. } => tool != "mct_delegate_orchestration",
        }
    }
}

/// Tool catalogue. `orchestrator_scope` swaps delegation tools:
/// removes `mct_delegate_orchestration`, adds
/// `mct_complete_orchestration` (recursion guard).
pub fn tool_definitions(orchestrator_scope: bool) -> Vec<Value> {
    let mut tools = vec![
        tool(
            "mct_list_models",
            "List Muse models available through Muse-Code-Teams, with context limits and valid reasoning efforts.",
            json!({"type": "object", "properties": {}}),
        ),
        tool(
            "mct_create_team",
            "Create a logical agent team bound to a workspace and default permission mode.",
            json!({
                "type": "object",
                "properties": {
                    "name": {"type": "string"},
                    "goal": {"type": "string"},
                    "workspace": {"type": "string", "description": "Absolute workspace directory."},
                    "permission_mode": {"type": "string", "enum": ["full-access", "auto", "supervised"]},
                },
                "required": ["workspace"],
            }),
        ),
        tool(
            "mct_spawn_agent",
            "Start a Muse worker (or, externally, any) agent with a prompt, model, reasoning effort and permission mode. Set wait=true to block until the agent finishes.",
            json!({
                "type": "object",
                "properties": {
                    "team_id": {"type": "string"},
                    "prompt": {"type": "string"},
                    "workspace": {"type": "string"},
                    "model": {"type": "string", "description": "Model id from mct_list_models."},
                    "provider": {"type": "string"},
                    "reasoning_effort": {"type": "string", "enum": ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"], "description": "Default high. 'none' is rejected for provider meta."},
                    "permission_mode": {"type": "string", "enum": ["full-access", "auto", "supervised"]},
                    "wait": {"type": "boolean", "default": false},
                    "timeout_secs": {"type":"integer","description":"Legacy alias for wait_timeout_secs."},
                    "run_timeout_secs":{"type":"integer","minimum":1,"maximum":86400,"description":"Optional hard turn deadline. Closes the session after the turn."},
                    "wait_timeout_secs":{"type":"integer","default":600,"maximum":86400,"description":"Only bounds wait=true. Never stops the agent."},
                    "queue":{"type":"boolean","default":false,"description":"External clients can wait in FIFO order for capacity."},
                    "queue_timeout_secs":{"type":"integer","minimum":1,"maximum":86400,"default":600},
                    "resume_agent_id":{"type":"string","description":"Resume a durable finished worker with a new prompt. External scope, same team and workspace."},
                    "depends_on":{"type":"string","description":"Wait for successful completion of this agent in the same explicit team before spawning."},
                    "dependency_timeout_secs":{"type":"integer","default":600,"maximum":86400},
                    "result_schema":{"type":"object","description":"Require JSON-only output matching this inline JSON Schema."},
                    "no_session_log": {"type": "boolean", "default": false, "description": "Run with memory-only sessions (used by echo-provider tests)."},
                },
                "required": ["prompt"],
            }),
        ),
        tool(
            "mct_get_agent_status",
            "Get the current status, streamed output, reasoning, tool calls and token usage of an agent.",
            json!({
                "type": "object",
                "properties": {"agent_id": {"type": "string"}},
                "required": ["agent_id"],
            }),
        ),
        tool(
            "mct_wait_agents",
            "Wait until one or more agents reach a terminal state (completed, failed or stopped).",
            json!({
                "type": "object",
                "properties": {
                    "agent_ids": {"type": "array", "items": {"type": "string"}},
                    "timeout_secs": {"type": "integer", "default": 600},
                },
                "required": ["agent_ids"],
            }),
        ),
        tool(
            "mct_steer_agent",
            "Send a steering message to a running agent, or a follow-up turn to a finished agent.",
            json!({
                "type": "object",
                "properties": {
                    "agent_id": {"type": "string"},
                    "message": {"type": "string"},
                },
                "required": ["agent_id", "message"],
            }),
        ),
        tool(
            "mct_stop_agent",
            "Interrupt an agent and shut down its Muse host process.",
            json!({
                "type": "object",
                "properties": {"agent_id": {"type": "string"}},
                "required": ["agent_id"],
            }),
        ),
        tool(
            "mct_wait_any",
            "Wait for the next terminal agent update. On resync, list agents again.",
            json!({"type":"object","properties":{
                "team_id":{"type":"string"},"timeout_secs":{"type":"integer","default":60}
            }}),
        ),
        tool(
            "mct_list_agents",
            "List compact agent summaries, newest first. Use mct_get_agent_status for full details.",
            json!({
                "type": "object",
                "properties": {
                    "team_id":{"type":"string"}, "status":{"type":"string"},
                    "since":{"type":"string","format":"date-time","description":"Inclusive updated_at lower bound."},
                    "until":{"type":"string","format":"date-time","description":"Exclusive updated_at upper bound."},
                    "fields":{"type":"array","minItems":1,"items":{"type":"string","enum":["agent_id","team_id","status","created_at","updated_at","historical","initial_context_used","context_used","prompt_bytes","role","workspace","model_id","provider_id","reasoning_effort","context_window","total_tokens","output","startup_bytes"]}},
                    "limit":{"type":"integer","default":100,"maximum":1000}
                },
            }),
        ),
    ];
    if orchestrator_scope {
        tools.push(tool(
            "mct_complete_orchestration",
            "Finish the delegated orchestration with a structured summary. Call exactly once when all workers are done.",
            json!({
                "type": "object",
                "properties": {
                    "summary": {"type": "string"},
                    "success": {"type": "boolean"},
                },
                "required": ["summary", "success"],
            }),
        ));
    } else {
        tools.push(tool(
            "mct_delegate_orchestration",
            "Delegate a whole goal to a Muse orchestrator agent. It receives its own restricted MCP endpoint, spawns workers itself (up to max_workers), and returns a structured report. Set wait=true (default) to block until the report is ready.",
            json!({
                "type": "object",
                "properties": {
                    "goal": {"type": "string"},
                    "steps":{"type":"array","minItems":1,"maxItems":32,"items":{"type":"string"},"description":"Sequential worker prompts in one workspace without an orchestrator model. Requires wait=true. Stops on failure."},
                    "provider":{"type":"string"}, "no_session_log":{"type":"boolean"},
                    "queue_timeout_secs":{"type":"integer"},"run_timeout_secs":{"type":"integer"},
                    "workspace": {"type": "string"},
                    "name": {"type": "string"},
                    "model": {"type": "string"},
                    "reasoning_effort": {"type": "string", "enum": ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"]},
                    "permission_mode": {"type": "string", "enum": ["full-access", "auto", "supervised"]},
                    "max_workers": {"type": "integer", "default": 4},
                    "wait": {"type": "boolean", "default": true},
                    "timeout_secs": {"type": "integer", "default": 1800},
                },
                "required": ["goal"],
            }),
        ));
    }
    tools
}

fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({"name": name, "description": description, "inputSchema": input_schema})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_scope_has_delegate_not_complete() {
        let names: Vec<String> = tool_definitions(false)
            .iter()
            .filter_map(|t| t.get("name").and_then(Value::as_str).map(str::to_string))
            .collect();
        assert!(names.contains(&"mct_delegate_orchestration".to_string()));
        assert!(!names.contains(&"mct_complete_orchestration".to_string()));
        assert!(names.iter().any(|n| n == "mct_wait_any"));
        assert_eq!(names.len(), 10);
    }

    #[test]
    fn orchestrator_scope_has_complete_not_delegate() {
        let names: Vec<String> = tool_definitions(true)
            .iter()
            .filter_map(|t| t.get("name").and_then(Value::as_str).map(str::to_string))
            .collect();
        assert!(names.contains(&"mct_complete_orchestration".to_string()));
        assert!(!names.contains(&"mct_delegate_orchestration".to_string()));
        assert!(names.iter().any(|n| n == "mct_wait_any"));
        assert_eq!(names.len(), 10);
    }
}
