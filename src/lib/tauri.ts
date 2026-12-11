// Typed Tauri IPC wrappers. When no Tauri backend is present (plain
// browser preview), a small in-memory demo backend keeps the UI
// explorable; the desktop app always uses the real commands.

import type {
  AgentDelta,
  AppSettings,
  AppStateDto,
  AuditEntry,
  CoreEvent,
  DelegateUiRequest,
  McpConnectInfo,
  ModelEntry,
  MusePathProbe,
  PendingApprovalsDto,
  SpawnUiRequest,
  Team,
  UserInputAnswer,
} from "../types/api";

export const isTauri =
  typeof window !== "undefined" &&
  ("__TAURI_INTERNALS__" in window || "__TAURI__" in window);

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: tauriInvoke } = await import("@tauri-apps/api/core");
  return tauriInvoke<T>(cmd, args);
}

export async function listenEvent<T>(
  event: string,
  handler: (payload: T) => void,
): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  const unlisten = await listen<T>(event, (e) => handler(e.payload));
  return unlisten;
}

// ---------------------------------------------------------------------------
// Demo backend (browser preview only)
// ---------------------------------------------------------------------------

const now = () => new Date().toISOString();
let demoSeq = 0;
const demoId = () => `demo-${++demoSeq}`;

const demoSettings: AppSettings = {
  muse_path: null,
  mcp_enabled: true,
  mcp_port: 47821,
  bearer_token: null,
  token_disabled: false,
  default_permission_mode: "supervised",
  max_concurrent_agents: 8,
  language: "de",
  theme: "system",
  autostart: false,
  minimize_to_tray: true,
};

const demoTeams: Team[] = [
  {
    id: "demo-team-1",
    name: "Demo-Team",
    goal: "Browser-Vorschau",
    workspace: "C:\\Users\\demo\\project",
    permission_mode: "supervised",
    created_at: now(),
  },
];

const demoAgents: AppStateDto["agents"] = [
  {
    agent_id: "demo-agent-orch",
    team_id: "demo-team-1",
    role: "orchestrator",
    session_id: "01900000-0000-7000-8000-000000000001",
    status: "running",
    model_id: "muse-spark-1.3",
    provider_id: "meta",
    reasoning_effort: "high",
    permission_mode: "supervised",
    workspace: "C:\\Users\\demo\\project",
    prompt: "Koordiniere die Demo-Aufgabe und delegiere an Worker.",
    parent_agent_id: null,
    output: "Ich plane zwei Worker-Schritte und starte sie parallel.\n",
    reasoning: "Zuerst die Aufgabe zerlegen, dann Worker zuweisen.\n",
    tool_calls: [
      { item_id: "t1", name: "mct_spawn_agent", status: "completed", summary: "Worker gestartet" },
    ],
    timeline: [
      { id: "r1", kind: "reasoning", text: "Zuerst die Aufgabe zerlegen, dann Worker zuweisen.\n", status: null, name: null, summary: null, at: now() },
      { id: "t1", kind: "tool", text: "", status: "completed", name: "mct_spawn_agent", summary: "Worker gestartet", at: now() },
      { id: "o1", kind: "output", text: "Ich plane zwei Worker-Schritte und starte sie parallel.\n", status: null, name: null, summary: null, at: now() },
    ],
    input_tokens: 1200,
    output_tokens: 340,
    total_tokens: 1540,
    context_used: 1540,
    context_window: 1007997,
    error: null,
    result_summary: null,
    seq: 0,
    historical: false,
    created_at: now(),
    updated_at: now(),
    finished_at: null,
  },
  {
    agent_id: "demo-agent-worker",
    team_id: "demo-team-1",
    role: "worker",
    session_id: "01900000-0000-7000-8000-000000000002",
    status: "running",
    model_id: "muse-spark-1.3",
    provider_id: "meta",
    reasoning_effort: "medium",
    permission_mode: "supervised",
    workspace: "C:\\Users\\demo\\project",
    prompt: "Prüfe das Projekt und berichte den Status.",
    parent_agent_id: "demo-agent-orch",
    output: "Projektstruktur wird analysiert …\n",
    reasoning: "",
    tool_calls: [],
    timeline: [],
    input_tokens: 640,
    output_tokens: 120,
    total_tokens: 760,
    context_used: 760,
    context_window: 1007997,
    error: null,
    result_summary: null,
    seq: 0,
    historical: false,
    created_at: now(),
    updated_at: now(),
    finished_at: null,
  },
];

const demoModels: ModelEntry[] = [
  {
    modelId: "muse-spark-1.3",
    displayLabel: "Muse Spark 1.3",
    providerId: "meta",
    profileId: "tbh",
    contextLimit: 1007997,
    outputLimit: 128000,
    isDefault: true,
    description: null,
    variants: null,
    defaultReasoningEffort: null,
  },
];

const demoAudit: AuditEntry[] = [
  {
    id: demoId(),
    at: now(),
    source: "external",
    tool: "mct_list_agents",
    agent_id: null,
    team_id: null,
    duration_ms: 4,
    success: true,
    message: null,
  },
];

function demoState(): AppStateDto {
  return {
    settings: { ...demoSettings },
    mcp_enabled: demoSettings.mcp_enabled,
    mcp_error: null,
    mcp_port: demoSettings.mcp_port,
    mcp_url: `http://127.0.0.1:${demoSettings.mcp_port}/mcp`,
    active_agents: demoAgents.filter((a) => a.status === "running").length,
    pending_approvals: 0,
    teams: [...demoTeams],
    agents: [...demoAgents],
  };
}

function demoConnectInfo(): McpConnectInfo {
  const url = `http://127.0.0.1:${demoSettings.mcp_port}/mcp`;
  let command = `claude mcp add --transport http --scope user muse-code-teams ${url}`;
  if (demoSettings.bearer_token) {
    command += ` --header "Authorization: Bearer ${demoSettings.bearer_token}"`;
  }
  return {
    url,
    port: demoSettings.mcp_port,
    token_required: !!demoSettings.bearer_token,
    claude_command: command,
    remove_command: "claude mcp remove --scope user muse-code-teams",
  };
}

// ---------------------------------------------------------------------------
// Public API (real Tauri or demo)
// ---------------------------------------------------------------------------

export async function getAppState(): Promise<AppStateDto> {
  if (!isTauri) return demoState();
  return invoke<AppStateDto>("get_app_state");
}

export async function setMcpEnabled(enabled: boolean): Promise<AppStateDto> {
  if (!isTauri) {
    demoSettings.mcp_enabled = enabled;
    return demoState();
  }
  return invoke<AppStateDto>("set_mcp_enabled", { enabled });
}

export async function createTeam(
  name: string | null,
  goal: string | null,
  workspace: string,
  permissionMode: string | null,
): Promise<Team> {
  if (!isTauri) {
    const team: Team = {
      id: demoId(),
      name: name ?? "Team",
      goal,
      workspace,
      permission_mode: (permissionMode as Team["permission_mode"]) ?? "supervised",
      created_at: now(),
    };
    demoTeams.push(team);
    return team;
  }
  return invoke<Team>("create_team", { name, goal, workspace, permissionMode });
}

export async function spawnAgentUi(request: SpawnUiRequest): Promise<AppStateDto["agents"][number]> {
  if (!isTauri) {
    const agent: AppStateDto["agents"][number] = {
      ...demoAgents[1],
      agent_id: demoId(),
      session_id: demoId(),
      prompt: request.prompt,
      workspace: request.workspace,
      model_id: request.model ?? null,
      reasoning_effort: request.reasoning_effort ?? "high",
      status: "running",
      output: "",
      reasoning: "",
      tool_calls: [],
      timeline: [],
      created_at: now(),
      updated_at: now(),
      finished_at: null,
      seq: 0,
      historical: false,
    };
    demoAgents.push(agent);
    return agent;
  }
  return invoke("spawn_agent_ui", { request });
}

export async function steerAgent(agentId: string, message: string) {
  if (!isTauri) {
    const agent = demoAgents.find((a) => a.agent_id === agentId);
    if (agent) {
      agent.status = "running";
      agent.output += `\n[steer] ${message}\n`;
      agent.finished_at = null;
    }
    return agent ?? demoAgents[0];
  }
  return invoke<AppStateDto["agents"][number]>("steer_agent", { agentId, message });
}

export async function stopAgent(agentId: string) {
  if (!isTauri) {
    const agent = demoAgents.find((a) => a.agent_id === agentId);
    if (agent) agent.status = "stopped";
    return agent ?? demoAgents[0];
  }
  return invoke<AppStateDto["agents"][number]>("stop_agent", { agentId });
}

export async function stopAllAgents() {
  if (!isTauri) {
    demoAgents.forEach((a) => {
      if (a.status === "running") a.status = "stopped";
    });
    return [...demoAgents];
  }
  return invoke<AppStateDto["agents"]>("stop_all_agents");
}

export async function listModels(forceRefresh: boolean): Promise<ModelEntry[]> {
  if (!isTauri) return demoModels;
  return invoke<ModelEntry[]>("list_models", { forceRefresh });
}

export async function getPendingApprovals(): Promise<PendingApprovalsDto> {
  if (!isTauri) return { approvals: [], user_inputs: [] };
  return invoke<PendingApprovalsDto>("get_pending_approvals");
}

export async function decideApproval(
  approvalId: string,
  choiceId: string | null,
  allow: boolean,
  feedback: string | null,
) {
  if (!isTauri) return { id: approvalId };
  return invoke("decide_approval", { approvalId, choiceId, allow, feedback });
}

export async function answerUserInput(userInputId: string, answers: UserInputAnswer[]) {
  if (!isTauri) return { id: userInputId };
  return invoke("answer_user_input", { userInputId, answers });
}

export async function getAuditLog(limit = 200): Promise<AuditEntry[]> {
  if (!isTauri) return [...demoAudit];
  return invoke<AuditEntry[]>("get_audit_log", { limit });
}

export async function getSettings(): Promise<AppSettings> {
  if (!isTauri) return { ...demoSettings };
  return invoke<AppSettings>("get_settings");
}

export async function saveSettings(settings: AppSettings): Promise<AppSettings> {
  if (!isTauri) {
    Object.assign(demoSettings, settings);
    return { ...demoSettings };
  }
  return invoke<AppSettings>("save_settings", { settings });
}

export async function testMusePath(path: string | null): Promise<MusePathProbe> {
  if (!isTauri) {
    return {
      ok: true,
      resolved_path: path || "C:\\Users\\demo\\AppData\\Local\\Programs\\muse\\muse.cmd",
      version: "Muse Code 1.4.28 (demo)",
      error: null,
    };
  }
  return invoke<MusePathProbe>("test_muse_path", { path });
}

export async function getMcpConnectInfo(): Promise<McpConnectInfo> {
  if (!isTauri) return demoConnectInfo();
  return invoke<McpConnectInfo>("get_mcp_connect_info");
}

export async function delegateOrchestrationUi(request: DelegateUiRequest) {
  if (!isTauri) {
    return { team_id: demoId(), orchestrator_agent_id: demoId(), orchestrator: demoAgents[0] };
  }
  return invoke("delegate_orchestration_ui", { request });
}

export async function pickWorkspaceFolder(): Promise<string | null> {
  if (!isTauri) return "C:\\Users\\demo\\project";
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({ directory: true, multiple: false });
  if (Array.isArray(selected)) return selected[0] ?? null;
  return selected ?? null;
}

export async function clearHistory(): Promise<void> {
  if (!isTauri) {
    for (let i = demoAgents.length - 1; i >= 0; i--) {
      if (demoAgents[i].historical) demoAgents.splice(i, 1);
    }
    return;
  }
  return invoke<void>("clear_history");
}

export async function openWorkspace(path: string): Promise<void> {
  if (!isTauri) return;
  return invoke<void>("open_workspace", { path });
}

export async function getAgent(agentId: string): Promise<AppStateDto["agents"][number] | null> {
  if (!isTauri) {
    const agent = demoAgents.find((a) => a.agent_id === agentId);
    return agent ? { ...agent } : null;
  }
  return invoke<AppStateDto["agents"][number] | null>("get_agent", { agentId });
}

export async function listTeams(): Promise<Team[]> {
  if (!isTauri) return [...demoTeams];
  return invoke<Team[]>("list_teams");
}

// Demo delta generator: produces 200 deltas/s for running demo
// agents so the browser preview can surface event floods. The
// store coalesces/append logic is the same path as production.
const demoSeqByAgent = new Map<string, number>();
const DEMO_PIECES = ["Ich ", "prüfe ", "die ", "Dateien ", "und ", "berichte ", "gleich. ", "\n"];

export function startDemoDeltaGenerator(onDelta: (delta: AgentDelta) => void): () => void {
  if (isTauri) return () => {};
  let piece = 0;
  const timer = window.setInterval(() => {
    const agent = demoAgents.find((a) => a.status === "running" || a.status === "starting");
    if (!agent) return;
    const seq = (demoSeqByAgent.get(agent.agent_id) ?? agent.seq ?? 0) + 1;
    demoSeqByAgent.set(agent.agent_id, seq);
    agent.seq = seq;
    const text = DEMO_PIECES[piece++ % DEMO_PIECES.length];
    onDelta({
      agent_id: agent.agent_id,
      item_id: "demo-item-1",
      output_append: text,
      reasoning_append: null,
      status: "running",
      seq_from: seq,
      seq,
    });
  }, 5); // 200 deltas/s
  return () => window.clearInterval(timer);
}

export type { AgentDelta, CoreEvent };
export const CORE_EVENT_NAME = "mct://core-event";
export const AGENT_DELTA_EVENT_NAME = "mct://agent-delta";
export const RESYNC_EVENT_NAME = "mct://resync";
export const MCP_STATUS_EVENT_NAME = "mct://mcp-status";
