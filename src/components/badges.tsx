import { useTranslation } from "react-i18next";
import type { AgentStatus } from "../types/api";

export const STATUS_DOT: Record<AgentStatus, string> = {
  starting: "bg-sky-400 animate-pulse",
  running: "bg-emerald-500 animate-pulse",
  waiting_approval: "bg-amber-500",
  waiting_input: "bg-amber-500",
  completed: "bg-zinc-400",
  failed: "bg-red-500",
  stopped: "bg-zinc-500",
};

export const STATUS_PILL: Record<AgentStatus, string> = {
  starting: "bg-sky-100 text-sky-800 dark:bg-sky-900/60 dark:text-sky-200",
  running: "bg-emerald-100 text-emerald-800 dark:bg-emerald-900/60 dark:text-emerald-200",
  waiting_approval: "bg-amber-100 text-amber-800 dark:bg-amber-900/60 dark:text-amber-200",
  waiting_input: "bg-amber-100 text-amber-800 dark:bg-amber-900/60 dark:text-amber-200",
  completed: "bg-zinc-200 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300",
  failed: "bg-red-100 text-red-800 dark:bg-red-900/60 dark:text-red-200",
  stopped: "bg-zinc-200 text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400",
};

export function StatusPill({ status }: { status: AgentStatus }) {
  const { t } = useTranslation();
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium ${STATUS_PILL[status]}`}
    >
      <span className={`h-2 w-2 rounded-full ${STATUS_DOT[status]}`} aria-hidden />
      {t(`status.${status}`)}
    </span>
  );
}

export function MiniBadge({ children, title }: { children: React.ReactNode; title?: string }) {
  return (
    <span
      title={title}
      className="inline-flex max-w-44 items-center truncate rounded bg-zinc-200/80 px-1.5 py-0.5 font-mono text-[11px] text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300"
    >
      {children}
    </span>
  );
}

export function shortId(id: string): string {
  return id.length > 12 ? `${id.slice(0, 8)}…` : id;
}
