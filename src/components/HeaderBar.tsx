import { useTranslation } from "react-i18next";
import { toast, useAppStore } from "../stores/useAppStore";
import type { AppLanguage } from "../i18n";
import { stopAllAgents } from "../lib/tauri";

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
  const setTheme = useAppStore((s) => s.setTheme);
  const setUiLanguage = useAppStore((s) => s.setUiLanguage);
  const loadAll = useAppStore((s) => s.loadAll);

  const activeCount = Object.values(agents).filter(
    (a) => a.status === "running" || a.status === "starting",
  ).length;
  const pendingCount = pending.approvals.length + pending.user_inputs.length;
  const language = (settings?.language as AppLanguage) || "de";
  const isDark = settings?.theme !== "light";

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
        <div className="text-[11px] text-zinc-500 dark:text-zinc-400">{t("app.subtitle")}</div>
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
              ? "border-emerald-300 bg-emerald-50 dark:border-emerald-800 dark:bg-emerald-950/60"
              : "border-amber-300 bg-amber-50 dark:border-amber-800 dark:bg-amber-950/60"
          }`}
          title={t("header.mcpToggleHint")}
        >
          <span
            className={`h-2.5 w-2.5 rounded-full ${
              mcpEnabled ? "animate-pulse bg-emerald-500" : "bg-amber-500"
            }`}
            aria-hidden
          />
          <span className="text-xs font-semibold">
            {mcpEnabled ? t("header.mcpActive") : t("header.mcpPaused")}
            <span className="ml-1 font-normal text-zinc-500 dark:text-zinc-400">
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
              mcpEnabled ? "bg-emerald-500" : "bg-zinc-400 dark:bg-zinc-600"
            }`}
          >
            <span
              className={`absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all ${
                mcpEnabled ? "left-[22px]" : "left-0.5"
              }`}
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
          className={`rounded-full px-2.5 py-1 text-xs font-medium transition-colors ${
            pendingCount > 0
              ? "animate-pulse bg-amber-500 font-bold text-white"
              : "bg-zinc-100 hover:bg-zinc-200 dark:bg-zinc-800 dark:hover:bg-zinc-700"
          }`}
        >
          {t("header.approvalsOpen", { count: pendingCount })}
        </button>

        <button
          type="button"
          onClick={() => {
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
          className="rounded-full bg-zinc-100 px-2.5 py-1 text-xs font-medium hover:bg-red-100 hover:text-red-700 dark:bg-zinc-800 dark:hover:bg-red-950 dark:hover:text-red-300"
        >
          {t("header.stopAll")}
        </button>
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={() => setConnectOpen(true)}
          className="rounded-md bg-sky-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-sky-500"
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

        <button
          type="button"
          onClick={() => void setTheme(isDark ? "light" : "dark")}
          className="rounded-md border border-zinc-300 px-2.5 py-1.5 text-xs font-medium hover:bg-zinc-200 dark:border-zinc-700 dark:hover:bg-zinc-800"
          aria-label={isDark ? t("header.themeLight") : t("header.themeDark")}
        >
          {isDark ? t("header.themeLight") : t("header.themeDark")}
        </button>
      </div>
    </header>
  );
}
