import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "./stores/useAppStore";
import {
  AGENT_DELTA_EVENT_NAME,
  CORE_EVENT_NAME,
  isTauri,
  listenEvent,
  MCP_STATUS_EVENT_NAME,
  RESYNC_EVENT_NAME,
  startDemoDeltaGenerator,
} from "./lib/tauri";
import type { AgentDelta, CoreEvent } from "./types/api";
import HeaderBar from "./components/HeaderBar";
import ConfirmDialog from "./components/ConfirmDialog";
import Sidebar from "./components/Sidebar";
import Toaster from "./components/Toaster";
import Dialog, { Sheet } from "./components/ui/Dialog";
import { DelegateForm, SpawnAgentForm } from "./components/SpawnForms";
import { toast } from "./stores/useAppStore";
import i18n from "./i18n";
import ApprovalDrawer from "./components/ApprovalDrawer";
import McpConnectDialog from "./components/McpConnectDialog";
import DashboardPage from "./pages/DashboardPage";
import ActivityPage from "./pages/ActivityPage";
import SettingsPage from "./pages/SettingsPage";

function LoadingSkeleton() {
  const { t } = useTranslation();
  const [show, setShow] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setShow(true), 150);
    return () => window.clearTimeout(timer);
  }, []);
  if (!show) {
    return (
      <main className="flex flex-1 items-center justify-center">
        <span className="sr-only" role="status">
          {t("common.loading")}
        </span>
      </main>
    );
  }
  return (
    <main className="flex flex-1" aria-hidden>
      <div className="w-[400px] shrink-0 space-y-2 border-r border-zinc-200 p-3 dark:border-zinc-800">
        {[0, 1, 2, 3].map((i) => (
          <div key={i} className="h-8 rounded bg-zinc-200/70 dark:bg-zinc-800" />
        ))}
      </div>
      <div className="flex-1 space-y-3 p-4">
        <div className="h-6 w-1/3 rounded bg-zinc-200/70 dark:bg-zinc-800" />
        <div className="h-4 w-2/3 rounded bg-zinc-200/50 dark:bg-zinc-800/70" />
        <div className="h-40 rounded bg-zinc-200/50 dark:bg-zinc-800/70" />
      </div>
      <span className="sr-only" role="status">
        {t("common.loading")}
      </span>
    </main>
  );
}

export default function App() {
  const { t } = useTranslation();
  const page = useAppStore((s) => s.page);
  const loaded = useAppStore((s) => s.loaded);
  const error = useAppStore((s) => s.error);
  const loadAll = useAppStore((s) => s.loadAll);
  const applyCoreEvent = useAppStore((s) => s.applyCoreEvent);
  const applyAgentDelta = useAppStore((s) => s.applyAgentDelta);
  const applyMcpStatus = useAppStore((s) => s.applyMcpStatus);
  const demoMode = useAppStore((s) => s.demoMode);
  const spawnSheet = useAppStore((s) => s.spawnSheet);
  const setSpawnSheet = useAppStore((s) => s.setSpawnSheet);
  const helpOpen = useAppStore((s) => s.helpOpen);
  const setHelpOpen = useAppStore((s) => s.setHelpOpen);
  const pendingPage = useAppStore((s) => s.pendingPage);
  const mcpError = useAppStore((s) => s.mcpError);
  const setPage = useAppStore((s) => s.setPage);

  useEffect(() => {
    void loadAll();
    if (!isTauri) {
      // Browser preview: simulate a 200 deltas/s agent stream.
      return startDemoDeltaGenerator((delta) => applyAgentDelta(delta));
    }
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    void (async () => {
      const unlistenCore = await listenEvent<CoreEvent>(CORE_EVENT_NAME, (event) => {
        applyCoreEvent(event);
      });
      if (disposed) unlistenCore();
      else unlisteners.push(unlistenCore);

      const unlistenDelta = await listenEvent<AgentDelta>(AGENT_DELTA_EVENT_NAME, (delta) => {
        applyAgentDelta(delta);
      });
      if (disposed) unlistenDelta();
      else unlisteners.push(unlistenDelta);

      const unlistenStatus = await listenEvent<{
        enabled: boolean;
        port: number;
        url?: string;
        error?: string | null;
      }>(MCP_STATUS_EVENT_NAME, (payload) => {
        applyMcpStatus(payload);
      });
      if (disposed) unlistenStatus();
      else unlisteners.push(unlistenStatus);

      const unlistenResync = await listenEvent<unknown>(RESYNC_EVENT_NAME, () => {
        void loadAll();
      });
      if (disposed) unlistenResync();
      else unlisteners.push(unlistenResync);
    })();
    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [applyAgentDelta, applyCoreEvent, applyMcpStatus, loadAll]);

  // Global keyboard shortcuts (Windows convention). None of these
  // trigger animations; dialogs open without motion on this path.
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.tagName === "SELECT" ||
        target?.isContentEditable === true;
      if (e.key === "?" && !typing) {
        e.preventDefault();
        setHelpOpen(true);
        return;
      }
      if (e.key === "Enter" && (e.ctrlKey || e.metaKey) && target?.tagName === "TEXTAREA") {
        const form = target.closest("form");
        if (form) {
          e.preventDefault();
          form.requestSubmit();
        }
        return;
      }
      if (!(e.ctrlKey || e.metaKey)) return;
      const key = e.key.toLowerCase();
      const state = useAppStore.getState();
      if (key === "n" && e.shiftKey) {
        e.preventDefault();
        state.setSpawnSheet("delegate");
      } else if (key === "n") {
        e.preventDefault();
        state.setSpawnSheet("agent");
      } else if (key === "a" && e.shiftKey) {
        e.preventDefault();
        state.setApprovalsOpen(true);
      } else if (key === "m" && e.shiftKey) {
        e.preventDefault();
        void state.toggleMcp().catch((err) =>
          toast.error(
            t("errors.actionFailed", {
              action: t("errors.toggleMcp"),
              message: err instanceof Error ? err.message : String(err),
            }),
          ),
        );
      } else if (key === "1") {
        e.preventDefault();
        state.setPage("dashboard");
      } else if (key === "2") {
        e.preventDefault();
        state.setPage("activity");
      } else if (key === "3") {
        e.preventDefault();
        state.setPage("settings");
      } else if (key === ",") {
        e.preventDefault();
        state.setPage("settings");
      } else if (key === "l") {
        e.preventDefault();
        document.getElementById("steer-input")?.focus();
      } else if (key === "b") {
        e.preventDefault();
        state.toggleSidebar();
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [setHelpOpen, t]);

  const isEn = (i18n.language ?? "de").startsWith("en");
  const modKey = isEn ? "Ctrl" : "Strg";
  const shiftKey = isEn ? "Shift" : "Umschalt";
  const shortcutRows: Array<[string, string]> = [
    [`${modKey}+N`, t("shortcuts.newAgent")],
    [`${modKey}+${shiftKey}+N`, t("shortcuts.newDelegation")],
    [`${modKey}+1 / 2 / 3`, `${t("shortcuts.dashboard")} / ${t("shortcuts.activity")} / ${t("shortcuts.settings")}`],
    [`${modKey}+,`, t("shortcuts.settings")],
    [`${modKey}+${shiftKey}+A`, t("shortcuts.approvals")],
    [`${modKey}+${shiftKey}+M`, t("shortcuts.toggleMcp")],
    [`${modKey}+L`, t("shortcuts.focusSteer")],
    [`${modKey}+Enter`, t("shortcuts.submitForm")],
    ["Esc", t("shortcuts.closeDialog")],
    ["↑ ↓ ← →", t("shortcuts.treeNavigate")],
    ["Enter", t("shortcuts.treeSelect")],
    [isEn ? "Del" : "Entf", t("shortcuts.treeStop")],
    [`${modKey}+B`, t("dashboard.toggleSidebar")],
    ["?", t("shortcuts.title")],
  ];

  return (
    <div className="flex h-full flex-col">
      <HeaderBar />
      {mcpError ? (
        <div
          className="flex flex-wrap items-center gap-2 border-b border-danger/30 bg-danger/10 px-4 py-2 text-sm text-danger-text"
          role="alert"
        >
          <span className="min-w-0 flex-1 break-words font-medium">
            {t("errors.mcpStartFailed", { error: mcpError })}
          </span>
          <button
            type="button"
            onClick={() => setPage("settings")}
            className="shrink-0 rounded-md border border-danger-text px-2.5 py-1 text-xs font-semibold hover:bg-danger/10"
          >
            {t("errors.openSettings")}
          </button>
        </div>
      ) : null}
      {demoMode ? (
        <div className="bg-amber-100 px-4 py-1.5 text-center text-xs font-medium text-amber-800 dark:bg-amber-950 dark:text-amber-200" role="status">
          {t("demo.banner")}
        </div>
      ) : null}
      {!loaded && error ? (
        <main className="flex flex-1 items-center justify-center p-6">
          <div className="max-w-md text-center" role="alert">
            <h2 className="text-lg font-bold">{t("errors.loadFailedTitle")}</h2>
            <p className="mt-2 text-sm text-zinc-600 dark:text-zinc-300">{t("errors.loadFailedHint")}</p>
            <p className="mt-3 break-words rounded bg-red-50 px-3 py-2 font-mono text-xs text-danger-text dark:bg-red-950/60 dark:text-danger-text">
              {error}
            </p>
            <button
              type="button"
              onClick={() => void loadAll()}
              className="mt-4 rounded-md bg-accent px-4 py-2 text-sm font-medium text-white hover:bg-accent/90"
            >
              {t("errors.retry")}
            </button>
          </div>
        </main>
      ) : !loaded ? (
        <LoadingSkeleton />
      ) : (
        <div className="flex min-h-0 flex-1">
          <Sidebar showTree={page === "dashboard"} />
          {page === "dashboard" ? (
            <DashboardPage />
          ) : page === "activity" ? (
            <ActivityPage />
          ) : (
            <SettingsPage />
          )}
        </div>
      )}
      <ApprovalDrawer />
      <McpConnectDialog />
      <Sheet
        open={spawnSheet !== null}
        onClose={() => setSpawnSheet(null)}
        title={spawnSheet === "delegate" ? t("spawn.delegateTitle") : t("spawn.title")}
        widthClassName="max-w-[560px]"
      >
        {spawnSheet === "delegate" ? <DelegateForm /> : <SpawnAgentForm />}
      </Sheet>
      <Dialog open={helpOpen} onClose={() => setHelpOpen(false)} title={t("shortcuts.title")} widthClassName="max-w-md">
        <dl className="space-y-1.5">
          {shortcutRows.map(([keys, label]) => (
            <div key={keys} className="flex items-center justify-between gap-4 text-sm">
              <dt className="font-mono text-xs font-semibold">{keys}</dt>
              <dd className="text-right text-zinc-600 dark:text-zinc-300">{label}</dd>
            </div>
          ))}
        </dl>
      </Dialog>
      <ConfirmDialog
        open={pendingPage !== null}
        title={t("settings.discardTitle")}
        message={t("settings.discardMessage")}
        confirmLabel={t("settings.discard")}
        onClose={() => useAppStore.setState({ pendingPage: null })}
        onConfirm={() => {
          if (pendingPage) useAppStore.getState().forcePage(pendingPage);
        }}
      />
      <Toaster />
    </div>
  );
}
