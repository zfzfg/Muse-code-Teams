import { useTranslation } from "react-i18next";
import { useAppStore } from "../stores/useAppStore";
import { MiniBadge } from "../components/badges";
import { TriangleAlert } from "lucide-react";

const SOURCE_KEY: Record<string, string> = {
  external: "activity.sourceExternal",
  orchestrator: "activity.sourceOrchestrator",
  ui: "activity.sourceUi",
  system: "activity.sourceSystem",
};

export default function ActivityPage() {
  const { t } = useTranslation();
  const audit = useAppStore((s) => s.audit);
  const refreshAudit = useAppStore((s) => s.refreshAudit);

  return (
    <main className="nice-scroll min-h-0 flex-1 overflow-y-auto p-4">
      <div className="mx-auto max-w-6xl">
        <div className="mb-3 flex items-center justify-between">
          <h2 className="text-lg font-bold">{t("activity.title")}</h2>
          <button
            type="button"
            onClick={() => void refreshAudit()}
            className="rounded-md border border-zinc-300 px-3 py-1.5 text-sm font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
          >
            {t("activity.refresh")}
          </button>
        </div>

        {audit.length === 0 ? (
          <p className="py-10 text-center text-sm text-zinc-500 dark:text-fg-muted">{t("activity.empty")}</p>
        ) : (
          <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-zinc-200 text-xs uppercase tracking-wide text-fg-muted dark:border-zinc-800">
                  <th className="px-3 py-2 font-semibold">{t("activity.time")}</th>
                  <th className="px-3 py-2 font-semibold">{t("activity.source")}</th>
                  <th className="px-3 py-2 font-semibold">{t("activity.tool")}</th>
                  <th className="px-3 py-2 font-semibold">{t("activity.agent")}</th>
                  <th className="px-3 py-2 font-semibold">{t("activity.duration")}</th>
                  <th className="px-3 py-2 font-semibold">{t("activity.result")}</th>
                </tr>
              </thead>
              <tbody>
                {audit.map((entry) => (
                  <tr key={entry.id} className="border-b border-zinc-100 last:border-0 dark:border-zinc-800/60">
                    <td className="whitespace-nowrap px-3 py-2 font-mono text-xs">
                      {new Date(entry.at).toLocaleString()}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2">
                      <MiniBadge>{t(SOURCE_KEY[entry.source] ?? entry.source)}</MiniBadge>
                    </td>
                    <td className="px-3 py-2 font-mono text-xs font-semibold">{entry.tool}</td>
                    <td className="px-3 py-2 font-mono text-xs text-zinc-500 dark:text-fg-muted">
                      {entry.agent_id ? entry.agent_id.slice(0, 8) : "—"}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 text-xs">
                      {entry.duration_ms !== null ? `${entry.duration_ms} ms` : "—"}
                    </td>
                    <td className="px-3 py-2">
                      {entry.success ? (
                        <span className="font-semibold text-live dark:text-live">{t("activity.ok")}</span>
                      ) : (
                        <span className="font-semibold text-danger-text dark:text-danger-text">{t("activity.failed")}</span>
                      )}
                      {entry.message === "full-access" ? (
                        <span
                          className="ml-2 inline-flex items-center gap-1 text-xs font-semibold text-danger-text"
                          title={t("permission.fullDesc")}
                        >
                          <TriangleAlert size={14} strokeWidth={1.75} aria-hidden />
                          {t("permission.full-access")}
                        </span>
                      ) : entry.message ? (
                        <span className="ml-2 text-xs text-zinc-500 dark:text-fg-muted">{entry.message}</span>
                      ) : null}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </main>
  );
}
