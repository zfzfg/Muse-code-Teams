import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../stores/useAppStore";
import { MiniBadge } from "../components/badges";
import { TriangleAlert } from "lucide-react";
import i18n from "../i18n";

const SOURCE_KEY: Record<string, string> = {
  external: "activity.sourceExternal",
  orchestrator: "activity.sourceOrchestrator",
  ui: "activity.sourceUi",
  system: "activity.sourceSystem",
};

const SOURCES = ["external", "orchestrator", "ui", "system"] as const;

function relativeTime(at: string): string {
  const diffMs = Date.now() - new Date(at).getTime();
  const abs = Math.abs(diffMs);
  const rtf = new Intl.RelativeTimeFormat(i18n.language, { numeric: "auto" });
  if (abs < 60_000) return rtf.format(-Math.round(diffMs / 1000), "second");
  if (abs < 3_600_000) return rtf.format(-Math.round(diffMs / 60_000), "minute");
  if (abs < 86_400_000) return rtf.format(-Math.round(diffMs / 3_600_000), "hour");
  return rtf.format(-Math.round(diffMs / 86_400_000), "day");
}

function absoluteTime(at: string): string {
  return new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "medium" }).format(
    new Date(at),
  );
}

export default function ActivityPage() {
  const { t } = useTranslation();
  const audit = useAppStore((s) => s.audit);
  const selectAgent = useAppStore((s) => s.selectAgent);
  const setPage = useAppStore((s) => s.setPage);
  const [sourceFilter, setSourceFilter] = useState<string>("all");
  const [onlyErrors, setOnlyErrors] = useState(false);
  const [search, setSearch] = useState("");

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return audit.filter((entry) => {
      if (sourceFilter !== "all" && entry.source !== sourceFilter) return false;
      if (onlyErrors && entry.success) return false;
      if (
        q &&
        !entry.tool.toLowerCase().includes(q) &&
        !(entry.agent_id ?? "").toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [audit, sourceFilter, onlyErrors, search]);

  const inputCls =
    "rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-sm focus:border-accent dark:border-zinc-700 dark:bg-zinc-900";

  return (
    <main className="nice-scroll min-h-0 flex-1 overflow-y-auto p-4">
      <div className="mx-auto max-w-6xl">
        <div className="mb-3 flex flex-wrap items-center gap-3">
          <h2 className="text-lg font-bold">{t("activity.title")}</h2>
          <span
            className="inline-flex items-center gap-1.5 rounded-full bg-live/15 px-2.5 py-1 text-xs font-semibold text-live"
            role="status"
          >
            <span className="h-2 w-2 rounded-full bg-live" aria-hidden />
            {t("activity.live")}
          </span>
          <div className="ml-auto flex flex-wrap items-center gap-2">
            <label className="sr-only" htmlFor="activity-source">
              {t("activity.filterSource")}
            </label>
            <select
              id="activity-source"
              value={sourceFilter}
              onChange={(e) => setSourceFilter(e.target.value)}
              className={inputCls}
            >
              <option value="all">{t("activity.allSources")}</option>
              {SOURCES.map((source) => (
                <option key={source} value={source}>
                  {t(SOURCE_KEY[source])}
                </option>
              ))}
            </select>
            <label className="flex items-center gap-1.5 text-sm">
              <input
                type="checkbox"
                checked={onlyErrors}
                onChange={(e) => setOnlyErrors(e.target.checked)}
              />
              {t("activity.onlyErrors")}
            </label>
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t("activity.searchPlaceholder")}
              aria-label={t("activity.searchPlaceholder")}
              className={`${inputCls} w-56`}
            />
          </div>
        </div>

        {filtered.length === 0 ? (
          <p className="py-10 text-center text-sm text-zinc-500 dark:text-zinc-400">{t("activity.empty")}</p>
        ) : (
          <div className="overflow-x-auto rounded-lg border border-border bg-panel">
            <table className="w-full text-left text-sm tabular-nums">
              <thead>
                <tr className="border-b border-border text-xs font-semibold text-fg-muted">
                  <th className="px-3 py-2">{t("activity.time")}</th>
                  <th className="px-3 py-2">{t("activity.source")}</th>
                  <th className="px-3 py-2">{t("activity.tool")}</th>
                  <th className="px-3 py-2">{t("activity.agent")}</th>
                  <th className="px-3 py-2">{t("activity.duration")}</th>
                  <th className="px-3 py-2">{t("activity.result")}</th>
                </tr>
              </thead>
              <tbody>
                {filtered.map((entry) => (
                  <tr key={entry.id} className="border-b border-zinc-100 last:border-0 dark:border-zinc-800/60">
                    <td className="whitespace-nowrap px-3 py-2 font-mono text-xs">
                      <span title={absoluteTime(entry.at)}>{relativeTime(entry.at)}</span>
                    </td>
                    <td className="whitespace-nowrap px-3 py-2">
                      <MiniBadge>{t(SOURCE_KEY[entry.source] ?? entry.source)}</MiniBadge>
                    </td>
                    <td className="px-3 py-2 font-mono text-xs font-semibold">{entry.tool}</td>
                    <td className="px-3 py-2 font-mono text-xs text-zinc-500 dark:text-zinc-400">
                      {entry.agent_id ? (
                        <button
                          type="button"
                          className="underline decoration-dotted underline-offset-2 hover:text-accent-text"
                          title={entry.agent_id}
                          onClick={() => {
                            selectAgent(entry.agent_id);
                            setPage("dashboard");
                          }}
                        >
                          {entry.agent_id.slice(0, 8)}
                        </button>
                      ) : (
                        "—"
                      )}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 text-xs">
                      {entry.duration_ms !== null ? `${entry.duration_ms} ms` : "—"}
                    </td>
                    <td className="px-3 py-2">
                      {entry.success ? (
                        <span className="font-semibold text-live">{t("activity.ok")}</span>
                      ) : (
                        <span className="font-semibold text-danger-text">{t("activity.failed")}</span>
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
                        <span className="ml-2 text-xs text-zinc-500 dark:text-zinc-400">{entry.message}</span>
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
