import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast, useAppStore } from "../stores/useAppStore";
import type { AppLanguage } from "../i18n";
import { stopAllAgents } from "../lib/tauri";
import ConfirmDialog from "./ConfirmDialog";

export default function HeaderBar() {
  const { t } = useTranslation();
  const mcpEnabled = useAppStore((s) => s.mcpEnabled);
  const mcpPort = useAppStore((s) => s.mcpPort);
  const settings = useAppStore((s) => s.settings);
  const agents = useAppStore((s) => s.agents);
  const pending = useAppStore((s) => s.pending);
  const page = useAppStore((s) => s.page);
  const setPage = useAppStore((s) => s.setPage);
  const setConnectOpen = useAppStore((s) => s.setConnectOpen);
  const setApprovalsOpen = useAppStore((s) => s.setApprovalsOpen);
  const toggleMcp = useAppStore((s) => s.toggleMcp);
  const setUiLanguage = useAppStore((s) => s.setUiLanguage);
  const loadAll = useAppStore((s) => s.loadAll);

  const activeCount = Object.values(agents).filter(
    (a) => a.status === "running" || a.status === "starting",
  ).length;
  const runningCount = Object.values(agents).filter(
    (a) => !["completed", "failed", "stopped"].includes(a.status),
  ).length;
  const [stopAllOpen, setStopAllOpen] = useState(false);
  const pendingCount = pending.approvals.length + pending.user_inputs.length;
  // One-shot bump when the open-approval count rises (AP-08) — motion
  // tied to the event, never a permanent pulse.
  const prevPendingRef = useRef(pendingCount);
  const [bump, setBump] = useState(false);
  useEffect(() => {
    if (pendingCount > prevPendingRef.current) {
      setBump(true);
      const timer = window.setTimeout(() => setBump(false), 220);
      prevPendingRef.current = pendingCount;
      return () => window.clearTimeout(timer);
    }
    prevPendingRef.current = pendingCount;
  }, [pendingCount]);
  const language = (settings?.language as AppLanguage) || "de";

  const navBtn = (key: string, target: "dashboard" | "activity" | "settings") => (
    <button
      type="button"
      onClick={() => setPage(target)}
      aria-current={page === target ? "page" : undefined}
      className={`rounded-md px-3 py-1.5 text-sm font-medium transition-colors ${
        page === target
          ? "bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900"
          : "text-zinc-600 hover:bg-zinc-200 hover:text-zinc-900 dark:text-zinc-300 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
      }`}
    >
      {t(key)}
    </button>
  );

  return (
    <header className="flex flex-wrap items-center gap-3 border-b border-zinc-200 bg-white px-4 py-2.5 dark:border-zinc-800 dark:bg-zinc-900">
      <div className="mr-1 leading-tight">
        <div className="text-base font-bold tracking-tight">{t("app.title")}</div>
        <div className="text-xs text-zinc-500 dark:text-fg-muted">{t("app.subtitle")}</div>
      </div>

      <nav className="flex items-center gap-1" aria-label="Primary">
        {navBtn("nav.dashboard", "dashboard")}
        {navBtn("nav.activity", "activity")}
        {navBtn("nav.settings", "settings")}
      </nav>

      <div className="mx-auto flex items-center gap-3">
        {/* Master MCP switch */}
        <div
          className={`flex items-center gap-2.5 rounded-full border px-3 py-1.5 ${
            mcpEnabled
              ? "border-live/40 bg-live/10"
              : "border-zinc-300 bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-800"
          }`}
          title={t("header.mcpToggleHint")}
        >
          <span
            className={`h-2.5 w-2.5 rounded-full ${
              mcpEnabled ? "bg-live" : "bg-fg-muted"
            }`}
            aria-hidden
          />
          <span className="text-xs font-semibold">
            {mcpEnabled ? t("header.mcpActive") : t("header.mcpPaused")}
            <span className="ml-1 font-normal text-zinc-500 dark:text-fg-muted">
              127.0.0.1:{mcpPort}
            </span>
          </span>
          <button
            type="button"
            role="switch"
            aria-checked={mcpEnabled}
            aria-label={t("header.mcpToggleHint")}
            onClick={() =>
              void toggleMcp().catch((err) =>
                toast.error(
                  t("errors.actionFailed", {
                    action: t("errors.toggleMcp"),
                    message: err instanceof Error ? err.message : String(err),
                  }),
                ),
              )
            }
            className={`relative h-6 w-11 rounded-full transition-colors ${
              mcpEnabled ? "bg-live" : "bg-zinc-400 dark:bg-zinc-600"
            }`}
          >
            <span
              className="mct-toggle-knob absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow"
              style={{ transform: mcpEnabled ? "translateX(20px)" : "translateX(0)" }}
            />
          </button>
          <span className="text-xs font-bold">{mcpEnabled ? t("header.mcpOn") : t("header.mcpOff")}</span>
        </div>

        <span className="rounded-full bg-zinc-100 px-2.5 py-1 text-xs font-medium dark:bg-zinc-800">
          {t("header.agentsActive", { count: activeCount })}
        </span>

        <button
          type="button"
          onClick={() => setApprovalsOpen(true)}
          className={`rounded-full px-2.5 py-1 text-xs font-medium ${
            pendingCount > 0
              ? `bg-attention font-bold text-attention-fg ${bump ? "approval-bump" : ""}`
              : "bg-zinc-100 hover:bg-zinc-200 dark:bg-zinc-800 dark:hover:bg-zinc-700"
          }`}
        >
          {t("header.approvalsOpen", { count: pendingCount })}
        </button>

        {runningCount > 0 ? (
          <button
            type="button"
            onClick={() => setStopAllOpen(true)}
            className="rounded-full bg-zinc-100 px-2.5 py-1 text-xs font-medium hover:bg-red-100 hover:text-danger-text dark:bg-zinc-800 dark:hover:bg-red-950 dark:hover:text-red-300"
          >
            {t("header.stopAll")}
          </button>
        ) : null}
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={() => setConnectOpen(true)}
          className="rounded-md bg-accent px-3 py-1.5 text-sm font-medium text-white hover:bg-accent/90"
        >
          {t("header.connectClaude")}
        </button>

        <div
          className="flex overflow-hidden rounded-md border border-zinc-300 text-xs font-semibold dark:border-zinc-700"
          role="group"
          aria-label={t("header.language")}
        >
          {(["de", "en"] as const).map((lang) => (
            <button
              key={lang}
              type="button"
              aria-pressed={language === lang}
              onClick={() => void setUiLanguage(lang)}
              className={`px-2.5 py-1.5 uppercase ${
                language === lang
                  ? "bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900"
                  : "bg-transparent text-zinc-600 hover:bg-zinc-200 dark:text-zinc-300 dark:hover:bg-zinc-800"
              }`}
            >
              {lang}
            </button>
          ))}
        </div>

      </div>
      <ConfirmDialog
        open={stopAllOpen}
        title={t("header.stopAllTitle")}
        message={t("header.stopAllMessage", { count: runningCount })}
        confirmLabel={t("header.stopAllConfirm", { count: runningCount })}
        onClose={() => setStopAllOpen(false)}
        onConfirm={() => {
          void stopAllAgents()
            .then(() => loadAll())
            .catch((err) =>
              toast.error(
                t("errors.actionFailed", {
                  action: t("errors.stopAll"),
                  message: err instanceof Error ? err.message : String(err),
                }),
              ),
            );
        }}
      />
    </header>
  );
}
