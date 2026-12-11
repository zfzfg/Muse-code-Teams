import { useTranslation } from "react-i18next";
import type { AgentStatus } from "../types/api";

export const STATUS_DOT: Record<AgentStatus, string> = {
  starting: "bg-fg-muted",
  running: "bg-live",
  waiting_approval: "bg-attention",
  waiting_input: "bg-attention",
  completed: "bg-fg-muted/50",
  failed: "bg-danger",
  stopped: "bg-fg-muted",
};

export const STATUS_PILL: Record<AgentStatus, string> = {
  starting: "bg-zinc-200 text-fg dark:bg-zinc-800 dark:text-fg",
  running: "bg-live/15 text-live",
  waiting_approval: "bg-attention text-attention-fg",
  waiting_input: "bg-attention text-attention-fg",
  completed: "bg-zinc-200 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300",
  failed: "bg-danger/15 text-danger-text",
  stopped: "bg-zinc-200 text-fg-muted dark:bg-zinc-800 dark:text-fg-muted",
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
      className="inline-flex max-w-44 items-center truncate rounded bg-zinc-200/80 px-1.5 py-0.5 font-mono text-xs text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300"
    >
      {children}
    </span>
  );
}

export function shortId(id: string): string {
  return id.length > 12 ? `${id.slice(0, 8)}…` : id;
}
