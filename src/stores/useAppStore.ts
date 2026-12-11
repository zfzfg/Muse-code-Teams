import { create } from "zustand";
import type {
  AgentDelta,
  AgentSnapshot,
  AppSettings,
  AuditEntry,
  CoreEvent,
  McpConnectInfo,
  ModelEntry,
  PendingApprovalsDto,
  Team,
} from "../types/api";
import * as api from "../lib/tauri";
import { setLanguage, type AppLanguage } from "../i18n";
import i18n from "../i18n";

export type Page = "dashboard" | "activity" | "settings";

export interface ToastItem {
  id: number;
  kind: "info" | "error" | "success";
  message: string;
  actionLabel?: string;
  onAction?: () => void;
}

let toastSeq = 0;
let lastApprovalToastAt = 0;

/** Windows notification when approvals arrive while unfocused. */
async function notifyApprovalWaiting(message: string) {
  if (typeof window === "undefined") return;
  if (!document.hidden && document.hasFocus()) return;
  try {
    const mod = await import("@tauri-apps/plugin-notification");
    let granted = await mod.isPermissionGranted();
    if (!granted) {
      granted = (await mod.requestPermission()) === "granted";
    }
    if (granted) {
      mod.sendNotification({ title: i18n.t("approvals.title"), body: message });
    }
    return;
  } catch {
    // Browser preview fallback.
    if ("Notification" in window && Notification.permission === "granted") {
      new Notification(i18n.t("approvals.title"), { body: message });
    }
  }
}

interface AppStore {
  loaded: boolean;
  loading: boolean;
  error: string | null;
  settings: AppSettings | null;
  mcpEnabled: boolean;
  mcpError: string | null;
  mcpPort: number;
  mcpUrl: string;
  teams: Team[];
  agents: Record<string, AgentSnapshot>;
  agentSeq: Record<string, number>;
  /** Recent delta timestamps per agent (AP-12 activity indicator). */
  agentActivity: Record<string, number[]>;
  selectedAgentId: string | null;
  pending: PendingApprovalsDto;
  audit: AuditEntry[];
  models: ModelEntry[];
  connectInfo: McpConnectInfo | null;
  page: Page;
  connectOpen: boolean;
  approvalsOpen: boolean;
  demoMode: boolean;
  toasts: ToastItem[];
  spawnSheet: "agent" | "delegate" | null;
  helpOpen: boolean;
  sidebarCollapsed: boolean;
  settingsDirty: boolean;
  pendingPage: Page | null;

  loadAll: () => Promise<void>;
  refreshTeams: () => Promise<void>;
  refreshPending: () => Promise<void>;
  refreshAudit: () => Promise<void>;
  refreshModels: (force: boolean) => Promise<void>;
  applyCoreEvent: (event: CoreEvent) => void;
  applyAgentDelta: (delta: AgentDelta) => void;
  reloadAgent: (agentId: string) => Promise<void>;
  applyMcpStatus: (payload: { enabled: boolean; port: number; url?: string; error?: string | null }) => void;
  selectAgent: (id: string | null) => void;
  setPage: (page: Page) => void;
  setConnectOpen: (open: boolean) => void;
  setApprovalsOpen: (open: boolean) => void;
  pushToast: (toast: Omit<ToastItem, "id">) => void;
  dismissToast: (id: number) => void;
  setSpawnSheet: (sheet: "agent" | "delegate" | null) => void;
  setHelpOpen: (open: boolean) => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
  toggleSidebar: () => void;
  setSettingsDirty: (dirty: boolean) => void;
  forcePage: (page: Page) => void;
  toggleMcp: () => Promise<void>;
  setTheme: (theme: "dark" | "light" | "system") => Promise<void>;
  setUiLanguage: (lang: AppLanguage) => Promise<void>;
  saveSettings: (settings: AppSettings) => Promise<AppSettings>;
}

/** Same tail caps as Rust `cap_tail` (512 KB output / 256 KB reasoning). */
export function capTail(text: string, maxChars: number): string {
  if (text.length <= maxChars) return text;
  return text.slice(text.length - maxChars);
}

export type ThemeSetting = "dark" | "light" | "system";

let systemThemeWatching = false;

export function resolveTheme(theme: string): "dark" | "light" {
  if (theme === "light") return "light";
  if (theme === "dark") return "dark";
  // "system" (and any legacy/unknown value) follows the OS setting.
  return typeof window !== "undefined" &&
    window.matchMedia?.("(prefers-color-scheme: dark)").matches
    ? "dark"
    : "light";
}

function applyTheme(theme: string) {
  document.documentElement.classList.toggle("dark", resolveTheme(theme) === "dark");
  try {
    window.localStorage.setItem("mct-theme", theme);
  } catch {
    // storage may be unavailable in restricted webviews
  }
  if (!systemThemeWatching && typeof window !== "undefined") {
    systemThemeWatching = true;
    const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
    mq?.addEventListener?.("change", () => {
      const current = useAppStore.getState().settings?.theme;
      if (!current || current === "system") {
        document.documentElement.classList.toggle("dark", mq.matches);
      }
    });
  }
}

export const useAppStore = create<AppStore>((set, get) => ({
  loaded: false,
  loading: false,
  error: null,
  settings: null,
  mcpEnabled: true,
  mcpError: null,
  mcpPort: 47821,
  mcpUrl: "http://127.0.0.1:47821/mcp",
  teams: [],
  agents: {},
  agentSeq: {},
  agentActivity: {},
  selectedAgentId: null,
  pending: { approvals: [], user_inputs: [] },
  audit: [],
  models: [],
  connectInfo: null,
  page: "dashboard",
  connectOpen: false,
  approvalsOpen: false,
  demoMode: !api.isTauri,
  toasts: [],
  spawnSheet: null,
  helpOpen: false,
  sidebarCollapsed: false,
  settingsDirty: false,
  pendingPage: null,

  loadAll: async () => {
    set({ loading: true, error: null });
    try {
      const [state, pending, audit, models] = await Promise.all([
        api.getAppState(),
        api.getPendingApprovals(),
        api.getAuditLog(200),
        api.listModels(false).catch(() => [] as ModelEntry[]),
      ]);
      const agents: Record<string, AgentSnapshot> = {};
      const agentSeq: Record<string, number> = {};
      for (const agent of state.agents) {
        agents[agent.agent_id] = agent;
        agentSeq[agent.agent_id] = agent.seq ?? 0;
      }
      const selected = get().selectedAgentId ?? state.agents[0]?.agent_id ?? null;
      applyTheme(state.settings.theme);
      if (state.settings.language === "de" || state.settings.language === "en") {
        if (i18n.language !== state.settings.language) {
          setLanguage(state.settings.language as AppLanguage);
        }
      }
      set({
        loaded: true,
        loading: false,
        settings: state.settings,
        mcpEnabled: state.mcp_enabled,
        mcpError: state.mcp_error ?? null,
        mcpPort: state.mcp_port,
        mcpUrl: state.mcp_url,
        teams: state.teams,
        agents,
        agentSeq,
        selectedAgentId: selected,
        pending,
        audit,
        models,
      });
    } catch (err) {
      set({
        loaded: false,
        loading: false,
        error: err instanceof Error ? err.message : String(err),
      });
    }
  },

  refreshPending: async () => {
    try {
      const pending = await api.getPendingApprovals();
      set({ pending });
    } catch {
      // keep last known pending state on transient errors
    }
  },

  refreshAudit: async () => {
    try {
      const audit = await api.getAuditLog(300);
      set({ audit });
    } catch {
      // keep last known audit state
    }
  },

  refreshModels: async (force: boolean) => {
    try {
      const models = await api.listModels(force);
      set({ models });
    } catch {
      // catalog may be unavailable while logged out; keep current list
    }
  },

  reloadAgent: async (agentId: string) => {
    try {
      const agent = await api.getAgent(agentId);
      if (agent) {
        set((s) => ({
          agents: { ...s.agents, [agent.agent_id]: agent },
          agentSeq: { ...s.agentSeq, [agent.agent_id]: agent.seq ?? 0 },
        }));
      }
    } catch {
      // Transient IPC errors surface via the next snapshot/resync.
    }
  },

  applyAgentDelta: (delta) => {
    const state = get();
    const agent = state.agents[delta.agent_id];
    if (!agent) {
      void state.reloadAgent(delta.agent_id);
      return;
    }
    const last = state.agentSeq[delta.agent_id] ?? agent.seq ?? 0;
    if (last > 0 && delta.seq <= last) return; // stale/duplicate
    if (delta.seq_from > last + 1) {
      // Gap in the sequence: reload the authoritative snapshot.
      void state.reloadAgent(delta.agent_id);
    }
    const updated: AgentSnapshot = {
      ...agent,
      output: delta.output_append
        ? capTail(agent.output + delta.output_append, 512 * 1024)
        : agent.output,
      reasoning: delta.reasoning_append
        ? capTail(agent.reasoning + delta.reasoning_append, 256 * 1024)
        : agent.reasoning,
      status: delta.status ?? agent.status,
      seq: delta.seq,
    };
    const nowTs = Date.now();
    const stamps = [...(state.agentActivity[delta.agent_id] ?? []), nowTs].filter(
      (ts) => nowTs - ts <= 5000,
    );
    set({
      agents: { ...state.agents, [delta.agent_id]: updated },
      agentSeq: { ...state.agentSeq, [delta.agent_id]: delta.seq },
      agentActivity: { ...state.agentActivity, [delta.agent_id]: stamps },
    });
  },

  refreshTeams: async () => {
    try {
      const teams = await api.listTeams();
      set({ teams });
    } catch {
      // Transient IPC errors surface via the next event/resync.
    }
  },

  applyCoreEvent: (event) => {
    const state = get();
    if (event.delta) {
      state.applyAgentDelta(event.delta);
      return;
    }
    if (event.agent) {
      const agents = { ...state.agents, [event.agent.agent_id]: event.agent };
      set({
        agents,
        agentSeq: { ...state.agentSeq, [event.agent.agent_id]: event.agent.seq ?? 0 },
      });
    }
    if (event.kind === "approval-updated") {
      void state.refreshPending();
      // Never auto-open the drawer: it would steal focus (e.g. while
      // typing in the steer field). Toast + optional OS notification.
      const nowTs = Date.now();
      if (nowTs - lastApprovalToastAt > 2000) {
        lastApprovalToastAt = nowTs;
        const agentId = event.agent_id ?? event.agent?.agent_id;
        const known = agentId ? state.agents[agentId] : undefined;
        const label =
          known?.model_id ??
          (agentId ? `${agentId.slice(0, 8)}…` : i18n.t("approvals.anonymousAgent"));
        const message = i18n.t("approvals.waitingToast", { agent: label });
        get().pushToast({
          kind: "info",
          message,
          actionLabel: i18n.t("approvals.openAction"),
          onAction: () => get().setApprovalsOpen(true),
        });
        void notifyApprovalWaiting(message);
      }
    }
    if (event.kind === "team-updated") {
      void state.refreshTeams();
    }
    if (event.kind === "audit" && event.audit) {
      const exists = state.audit.some((a) => a.id === event.audit!.id);
      if (!exists) {
        set({ audit: [event.audit, ...state.audit].slice(0, 500) });
      }
    }
  },

  applyMcpStatus: (payload) => {
    set({
      mcpEnabled: payload.enabled,
      mcpError: payload.error ?? null,
      mcpPort: payload.port,
      mcpUrl: payload.url ?? `http://127.0.0.1:${payload.port}/mcp`,
      settings: get().settings
        ? { ...get().settings!, mcp_enabled: payload.enabled, mcp_port: payload.port }
        : get().settings,
    });
  },

  pushToast: (toast) => {
    const item: ToastItem = { ...toast, id: ++toastSeq };
    set((s) => {
      const next = [...s.toasts, item];
      // Stack max 3: drop the oldest non-error toast first.
      while (next.length > 3) {
        const idx = next.findIndex((t) => t.kind !== "error");
        next.splice(idx === -1 ? 0 : idx, 1);
      }
      return { toasts: next };
    });
  },

  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

  setSpawnSheet: (sheet) => set({ spawnSheet: sheet }),
  setHelpOpen: (open) => set({ helpOpen: open }),
  setSidebarCollapsed: (collapsed) => set({ sidebarCollapsed: collapsed }),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),

  selectAgent: (id) => set({ selectedAgentId: id }),
  setPage: (page) => {
    const state = get();
    if (state.page === "settings" && page !== "settings" && state.settingsDirty) {
      set({ pendingPage: page });
      return;
    }
    set({ page });
  },
  forcePage: (page) => set({ page, pendingPage: null, settingsDirty: false }),
  setSettingsDirty: (dirty) => set({ settingsDirty: dirty }),
  setConnectOpen: (open) => set({ connectOpen: open }),
  setApprovalsOpen: (open) => set({ approvalsOpen: open }),

  toggleMcp: async () => {
    const next = !get().mcpEnabled;
    // Optimistic flip so the switch reacts instantly (the backend
    // gate flips in the same call for the desktop app).
    set({ mcpEnabled: next });
    try {
      const dto = await api.setMcpEnabled(next);
      set({
        mcpEnabled: dto.mcp_enabled,
        mcpPort: dto.mcp_port,
        mcpUrl: dto.mcp_url,
        settings: dto.settings,
      });
    } catch (err) {
      set({ mcpEnabled: !next, error: err instanceof Error ? err.message : String(err) });
      throw err;
    }
  },

  setTheme: async (theme) => {
    applyTheme(theme);
    const current = get().settings;
    if (!current) return;
    const next = { ...current, theme };
    set({ settings: next });
    try {
      const saved = await api.saveSettings(next);
      set({ settings: saved });
    } catch {
      // theme stays applied locally; persistence retries on next save
    }
  },

  setUiLanguage: async (lang) => {
    setLanguage(lang);
    const current = get().settings;
    if (!current) return;
    const next = { ...current, language: lang };
    set({ settings: next });
    try {
      const saved = await api.saveSettings(next);
      set({ settings: saved });
    } catch {
      // language stays applied locally
    }
  },

  saveSettings: async (settings) => {
    const saved = await api.saveSettings(settings);
    applyTheme(saved.theme);
    if (saved.language === "de" || saved.language === "en") {
      setLanguage(saved.language as AppLanguage);
    }
    set({
      settings: saved,
      mcpEnabled: saved.mcp_enabled,
      mcpPort: saved.mcp_port,
      mcpUrl: `http://127.0.0.1:${saved.mcp_port}/mcp`,
    });
    return saved;
  },
}));

/** Imperative toast API for catch sites outside React components. */
export const toast = {
  error(message: string, actionLabel?: string, onAction?: () => void) {
    useAppStore.getState().pushToast({ kind: "error", message, actionLabel, onAction });
  },
  info(message: string, actionLabel?: string, onAction?: () => void) {
    useAppStore.getState().pushToast({ kind: "info", message, actionLabel, onAction });
  },
  success(message: string) {
    useAppStore.getState().pushToast({ kind: "success", message });
  },
};
