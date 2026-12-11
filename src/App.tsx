import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "./stores/useAppStore";
import { CORE_EVENT_NAME, isTauri, listenEvent, MCP_STATUS_EVENT_NAME } from "./lib/tauri";
import type { CoreEvent } from "./types/api";
import HeaderBar from "./components/HeaderBar";
import ApprovalDrawer from "./components/ApprovalDrawer";
import McpConnectDialog from "./components/McpConnectDialog";
import DashboardPage from "./pages/DashboardPage";
import ActivityPage from "./pages/ActivityPage";
import SettingsPage from "./pages/SettingsPage";

export default function App() {
  const { t } = useTranslation();
  const page = useAppStore((s) => s.page);
  const loaded = useAppStore((s) => s.loaded);
  const loadAll = useAppStore((s) => s.loadAll);
  const applyCoreEvent = useAppStore((s) => s.applyCoreEvent);
  const applyMcpStatus = useAppStore((s) => s.applyMcpStatus);
  const demoMode = useAppStore((s) => s.demoMode);

  useEffect(() => {
    void loadAll();
    if (!isTauri) return;
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    void (async () => {
      const unlistenCore = await listenEvent<CoreEvent>(CORE_EVENT_NAME, (event) => {
        applyCoreEvent(event);
      });
      if (disposed) unlistenCore();
      else unlisteners.push(unlistenCore);

      const unlistenStatus = await listenEvent<{ enabled: boolean; port: number; url?: string }>(
        MCP_STATUS_EVENT_NAME,
        (payload) => {
          applyMcpStatus(payload);
          void useAppStore.getState().loadAll();
        },
      );
      if (disposed) unlistenStatus();
      else unlisteners.push(unlistenStatus);
    })();
    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [applyCoreEvent, applyMcpStatus, loadAll]);

  return (
    <div className="flex h-full flex-col">
      <HeaderBar />
      {demoMode ? (
        <div className="bg-amber-100 px-4 py-1.5 text-center text-xs font-medium text-amber-800 dark:bg-amber-950 dark:text-amber-200" role="status">
          {t("demo.banner")}
        </div>
      ) : null}
      {!loaded ? (
        <main className="flex flex-1 items-center justify-center text-sm text-zinc-500 dark:text-zinc-400">
          {t("common.loading")}
        </main>
      ) : page === "dashboard" ? (
        <DashboardPage />
      ) : page === "activity" ? (
        <ActivityPage />
      ) : (
        <SettingsPage />
      )}
      <ApprovalDrawer />
      <McpConnectDialog />
    </div>
  );
}
