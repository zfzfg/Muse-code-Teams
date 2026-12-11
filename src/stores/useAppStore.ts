import { create } from "zustand";
import type {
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

interface AppStore {
  loaded: boolean;
  loading: boolean;
  error: string | null;
  settings: AppSettings | null;
  mcpEnabled: boolean;
  mcpPort: number;
  mcpUrl: string;
  teams: Team[];
  agents: Record<string, AgentSnapshot>;
  selectedAgentId: string | null;
  pending: PendingApprovalsDto;
  audit: AuditEntry[];
  models: ModelEntry[];
  connectInfo: McpConnectInfo | null;
  page: Page;
  connectOpen: boolean;
  approvalsOpen: boolean;
  demoMode: boolean;

  loadAll: () => Promise<void>;
  refreshPending: () => Promise<void>;
  refreshAudit: () => Promise<void>;
  refreshModels: (force: boolean) => Promise<void>;
  applyCoreEvent: (event: CoreEvent) => void;
  applyMcpStatus: (payload: { enabled: boolean; port: number; url?: string }) => void;
  selectAgent: (id: string | null) => void;
  setPage: (page: Page) => void;
  setConnectOpen: (open: boolean) => void;
  setApprovalsOpen: (open: boolean) => void;
  toggleMcp: () => Promise<void>;
  setTheme: (theme: "dark" | "light") => Promise<void>;
  setUiLanguage: (lang: AppLanguage) => Promise<void>;
  saveSettings: (settings: AppSettings) => Promise<AppSettings>;
}

function applyTheme(theme: string) {
  document.documentElement.classList.toggle("dark", theme !== "light");
}

export const useAppStore = create<AppStore>((set, get) => ({
  loaded: false,
  loading: false,
  error: null,
  settings: null,
  mcpEnabled: true,
  mcpPort: 47821,
  mcpUrl: "http://127.0.0.1:47821/mcp",
  teams: [],
  agents: {},
  selectedAgentId: null,
  pending: { approvals: [], user_inputs: [] },
  audit: [],
  models: [],
  connectInfo: null,
  page: "dashboard",
  connectOpen: false,
  approvalsOpen: false,
  demoMode: !api.isTauri,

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
      for (const agent of state.agents) agents[agent.agent_id] = agent;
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
        mcpPort: state.mcp_port,
        mcpUrl: state.mcp_url,
        teams: state.teams,
        agents,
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

  applyCoreEvent: (event) => {
    const state = get();
    if (event.agent) {
      const agents = { ...state.agents, [event.agent.agent_id]: event.agent };
      set({ agents });
    }
    if (event.kind === "approval-updated") {
      void state.refreshPending();
      if (event.agent) {
        set({ approvalsOpen: true });
      }
    }
    if (event.kind === "team-updated") {
      void state.loadAll();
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
      mcpPort: payload.port,
      mcpUrl: payload.url ?? `http://127.0.0.1:${payload.port}/mcp`,
      settings: get().settings
        ? { ...get().settings!, mcp_enabled: payload.enabled, mcp_port: payload.port }
        : get().settings,
    });
  },

  selectAgent: (id) => set({ selectedAgentId: id }),
  setPage: (page) => set({ page }),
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
