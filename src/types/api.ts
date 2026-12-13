// IPC / event types mirroring the Rust DTOs in mct-core + src-tauri.

export type PermissionMode = "full-access" | "auto" | "supervised";
export type AgentRole = "worker" | "orchestrator";
export type AgentStatus =
  | "starting"
  | "running"
  | "waiting_approval"
  | "waiting_input"
  | "completed"
  | "failed"
  | "stopped";

export interface AppSettings {
  muse_path: string | null;
  mcp_enabled: boolean;
  mcp_port: number;
  bearer_token: string | null;
  token_disabled: boolean;
  default_permission_mode: PermissionMode;
  max_concurrent_agents: number;
  language: string;
  theme: string;
  autostart: boolean;
  minimize_to_tray: boolean;
}

export interface Team {
  id: string;
  name: string;
  goal: string | null;
  workspace: string;
  permission_mode: PermissionMode;
  created_at: string;
}

export interface TimelineItem {
  id: string;
  kind: string;
  text: string;
  status: string | null;
  name: string | null;
  summary: string | null;
  at: string;
}

export interface ToolCallRecord {
  item_id: string;
  name: string | null;
  status: string | null;
  summary: string | null;
}

export interface AgentSnapshot {
  agent_id: string;
  team_id: string;
  role: AgentRole;
  session_id: string;
  status: AgentStatus;
  model_id: string | null;
  provider_id: string | null;
  reasoning_effort: string | null;
  permission_mode: PermissionMode;
  workspace: string;
  prompt: string;
  parent_agent_id: string | null;
  output: string;
  reasoning: string;
  tool_calls: ToolCallRecord[];
  timeline: TimelineItem[];
  input_tokens: number | null;
  output_tokens: number | null;
  total_tokens: number | null;
  context_used: number | null;
  context_window: number | null;
  error: string | null;
  result?: unknown;
  startup_bytes?: Record<string, number>;
  initial_context_used?: number | null;
  result_summary: string | null;
  seq: number;
  historical: boolean;
  created_at: string;
  updated_at: string;
  finished_at: string | null;
}

export interface ApprovalChoiceView {
  choice_id: string;
  label: string;
  decision: string | null;
  scope: string | null;
  accepts_feedback: boolean;
}

export type ApprovalStatus = "pending" | "decided" | "expired";

export interface ApprovalItem {
  id: string;
  agent_id: string;
  session_id: string;
  requirement_id: unknown;
  choices: ApprovalChoiceView[];
  status: ApprovalStatus;
  tool_name: string | null;
  subject_summary: string | null;
  reviewer_reason: string | null;
  raw_params?: unknown;
  created_at: string;
}

export interface UserInputQuestion {
  id: string;
  header?: string;
  question: string;
  options?: Array<{ label?: string; description?: string }>;
  selection?: { kind?: string; mode?: string; minSelections?: number; maxSelections?: number } | string;
}

export interface UserInputItem {
  id: string;
  agent_id: string;
  session_id: string;
  questions: UserInputQuestion[];
  status: ApprovalStatus;
  created_at: string;
}

export interface UserInputAnswer {
  questionId: string;
  selectedLabel?: string;
  selectedLabels?: string[];
  freeText?: string;
  note?: string;
}

export interface AuditEntry {
  id: string;
  at: string;
  source: string;
  tool: string;
  agent_id: string | null;
  team_id: string | null;
  duration_ms: number | null;
  success: boolean;
  message: string | null;
}

export interface AgentDelta {
  agent_id: string;
  item_id: string | null;
  output_append: string | null;
  reasoning_append: string | null;
  status: AgentStatus | null;
  seq_from: number;
  seq: number;
}

export interface CoreEvent {
  kind: string;
  agent_id: string | null;
  team_id: string | null;
  agent: AgentSnapshot | null;
  approval: ApprovalItem | null;
  user_input: UserInputItem | null;
  audit: AuditEntry | null;
  delta: AgentDelta | null;
  message: string | null;
  at: string;
}

export interface ModelEntry {
  modelId: string;
  displayLabel: string | null;
  providerId: string | null;
  profileId: string | null;
  contextLimit: number | null;
  outputLimit: number | null;
  isDefault: boolean;
  description: string | null;
  variants: string[] | null;
  defaultReasoningEffort: string | null;
}

export interface AppStateDto {
  settings: AppSettings;
  mcp_enabled: boolean;
  mcp_error: string | null;
  mcp_port: number;
  mcp_url: string;
  active_agents: number;
  pending_approvals: number;
  teams: Team[];
  agents: AgentSnapshot[];
}

export interface PendingApprovalsDto {
  approvals: ApprovalItem[];
  user_inputs: UserInputItem[];
}

export interface MusePathProbe {
  ok: boolean;
  resolved_path: string | null;
  version: string | null;
  error: string | null;
}

export interface McpConnectInfo {
  url: string;
  port: number;
  token_required: boolean;
  claude_command: string;
  remove_command: string;
}

export interface SpawnUiRequest {
  prompt: string;
  workspace: string;
  team_id?: string | null;
  model?: string | null;
  provider?: string | null;
  reasoning_effort?: string | null;
  permission_mode?: string | null;
}

export interface DelegateUiRequest {
  goal: string;
  workspace: string;
  name?: string | null;
  model?: string | null;
  reasoning_effort?: string | null;
  permission_mode?: string | null;
  max_workers?: number | null;
}
