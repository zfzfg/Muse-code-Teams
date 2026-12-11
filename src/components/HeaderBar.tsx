import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Ellipsis } from "lucide-react";
import { toast, useAppStore } from "../stores/useAppStore";
import type { AppLanguage } from "../i18n";
import { stopAllAgents } from "../lib/tauri";
import ConfirmDialog from "./ConfirmDialog";

/** Slim 44px header (AP-10): MCP switch left; approvals badge,
 *  connect button and the overflow menu right. Navigation lives in
 *  the sidebar; language/theme live in the overflow/settings. */
export default function HeaderBar() {
  const { t } = useTranslation();
  const mcpEnabled = useAppStore((s) => s.mcpEnabled);
  const mcpPort = useAppStore((s) => s.mcpPort);
  const settings = useAppStore((s) => s.settings);
  const agents = useAppStore((s) => s.agents);
  const pending = useAppStore((s) => s.pending);
  const setConnectOpen = useAppStore((s) => s.setConnectOpen);
  const setApprovalsOpen = useAppStore((s) => s.setApprovalsOpen);
  const toggleMcp = useAppStore((s) => s.toggleMcp);
  const setUiLanguage = useAppStore((s) => s.setUiLanguage);
  const loadAll = useAppStore((s) => s.loadAll);
  const setHelpOpen = useAppStore((s) => s.setHelpOpen);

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

  const runningCount = Object.values(agents).filter(
    (a) => !["completed", "failed", "stopped"].includes(a.status),
  ).length;
  const [stopAllOpen, setStopAllOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  const language = (settings?.language as AppLanguage) || "de";

  useEffect(() => {
    if (!menuOpen) return;
    const onPointerDown = (e: PointerEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    };
    document.addEventListener("pointerdown", onPointerDown);
    return () => document.removeEventListener("pointerdown", onPointerDown);
  }, [menuOpen]);

  return (
    <header className="flex h-11 shrink-0 flex-nowrap items-center gap-3 border-b border-border bg-panel px-3">
      {/* Master MCP switch */}
      <div
        className={`flex items-center gap-2.5 rounded-full border px-3 py-1 ${
          mcpEnabled
            ? "border-live/40 bg-live/10"
            : "border-zinc-300 bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-800"
        }`}
        title={t("header.mcpToggleHint")}
      >
        <span
          className={`h-2.5 w-2.5 rounded-full ${mcpEnabled ? "bg-live" : "bg-fg-muted"}`}
          aria-hidden
        />
        <span className="whitespace-nowrap text-xs font-semibold">
          {mcpEnabled ? t("header.mcpActive") : t("header.mcpPaused")}
          <span className="ml-1 hidden font-normal text-fg-muted min-[1100px]:inline">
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
          className={`relative h-6 w-11 shrink-0 rounded-full ${
            mcpEnabled ? "bg-live" : "bg-zinc-400 dark:bg-zinc-600"
          }`}
        >
          <span
            className="mct-toggle-knob absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white shadow"
            style={{ transform: mcpEnabled ? "translateX(20px)" : "translateX(0)" }}
          />
        </button>
        <span className="hidden text-xs font-bold sm:inline">
          {mcpEnabled ? t("header.mcpOn") : t("header.mcpOff")}
        </span>
      </div>

      <div className="ml-auto flex items-center gap-2">
        <button
          type="button"
          onClick={() => setApprovalsOpen(true)}
          className={`whitespace-nowrap rounded-full px-2.5 py-1 text-xs font-medium ${
            pendingCount > 0
              ? `bg-attention font-bold text-attention-fg ${bump ? "approval-bump" : ""}`
              : "bg-zinc-100 hover:bg-zinc-200 dark:bg-zinc-800 dark:hover:bg-zinc-700"
          }`}
        >
          {t("header.approvalsOpen", { count: pendingCount })}
        </button>

        <button
          type="button"
          onClick={() => setConnectOpen(true)}
          className="whitespace-nowrap rounded-md bg-accent px-3 py-1.5 text-sm font-medium text-white hover:bg-accent/90"
        >
          {t("header.connectClaude")}
        </button>

        <div className="relative" ref={menuRef}>
          <button
            type="button"
            aria-haspopup="menu"
            aria-expanded={menuOpen}
            aria-label={t("header.stopAll")}
            title={t("shortcuts.title")}
            onClick={() => setMenuOpen((v) => !v)}
            onKeyDown={(e) => {
              if (e.key === "Escape") setMenuOpen(false);
            }}
            className="rounded-md border border-zinc-300 p-1.5 hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
          >
            <Ellipsis size={16} strokeWidth={1.75} aria-hidden />
          </button>
          {menuOpen ? (
            <div
              role="menu"
              className="absolute right-0 z-40 mt-1 w-60 rounded-lg border border-border bg-panel p-1 shadow-xl"
            >
              {runningCount > 0 ? (
                <button
                  type="button"
                  role="menuitem"
                  className="w-full rounded-md px-2 py-1.5 text-left text-sm font-medium text-danger-text hover:bg-danger/10"
                  onClick={() => {
                    setMenuOpen(false);
                    setStopAllOpen(true);
                  }}
                >
                  {t("header.stopAll")}
                </button>
              ) : null}
              <button
                type="button"
                role="menuitem"
                className="w-full rounded-md px-2 py-1.5 text-left text-sm hover:bg-zinc-100 dark:hover:bg-zinc-800"
                onClick={() => {
                  setMenuOpen(false);
                  setHelpOpen(true);
                }}
              >
                {t("shortcuts.title")} (?)
              </button>
              <div className="my-1 border-t border-border" role="separator" />
              <div className="flex items-center justify-between px-2 py-1.5">
                <span className="text-sm">{t("header.language")}</span>
                <span className="flex overflow-hidden rounded-md border border-zinc-300 text-xs font-semibold dark:border-zinc-700" role="group" aria-label={t("header.language")}>
                  {(["de", "en"] as const).map((lang) => (
                    <button
                      key={lang}
                      type="button"
                      aria-pressed={language === lang}
                      onClick={() => void setUiLanguage(lang)}
                      className={`px-2.5 py-1 uppercase ${
                        language === lang
                          ? "bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900"
                          : "text-zinc-600 hover:bg-zinc-200 dark:text-zinc-300 dark:hover:bg-zinc-800"
                      }`}
                    >
                      {lang}
                    </button>
                  ))}
                </span>
              </div>
            </div>
          ) : null}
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
