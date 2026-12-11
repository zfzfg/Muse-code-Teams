import type { AgentSnapshot, AppSettings } from "../types/api";

export function makeAgent(overrides: Partial<AgentSnapshot> = {}): AgentSnapshot {
  return {
    agent_id: "agent-1",
    session_id: "session-1",
    team_id: "team-1",
    parent_agent_id: null,
    role: "worker",
    status: "running",
    prompt: "Do the thing",
    workspace: "C:\\work\\project",
    model_id: "test-model",
    provider_id: "test-provider",
    reasoning_effort: "high",
    permission_mode: "supervised",
    input_tokens: 10,
    output_tokens: 20,
    total_tokens: 30,
    context_window: 1000,
    context_used: 100,
    output: "",
    reasoning: "",
    tool_calls: [],
    timeline: [],
    error: null,
    result_summary: null,
    seq: 0,
    historical: false,
    created_at: "2026-01-01T00:00:00Z",
    updated_at: "2026-01-01T00:00:00Z",
    finished_at: null,
    ...overrides,
  };
}

export function makeSettings(overrides: Partial<AppSettings> = {}): AppSettings {
  return {
    muse_path: null,
    mcp_enabled: true,
    mcp_port: 47821,
    bearer_token: "test-token",
    token_disabled: false,
    default_permission_mode: "supervised",
    max_concurrent_agents: 8,
    language: "de",
    theme: "system",
    autostart: false,
    minimize_to_tray: true,
    ...overrides,
  };
}
