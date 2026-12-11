import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowDown,
  Check,
  Copy,
  FolderOpen,
  LoaderCircle,
  TriangleAlert,
  X,
} from "lucide-react";
import { toast, useAppStore } from "../stores/useAppStore";
import { openWorkspace, steerAgent, stopAgent } from "../lib/tauri";
import { MiniBadge, StatusPill } from "./badges";
import type { TimelineItem } from "../types/api";
import i18n from "../i18n";

function formatNumber(value: number | null, locale?: string): string {
  return value === null ? "—" : new Intl.NumberFormat(locale).format(value);
}

function ToolStatusIcon({ status }: { status: string | null }) {
  if (status && /fail|error/i.test(status)) {
    return <X size={14} strokeWidth={1.75} className="shrink-0 text-danger-text" aria-hidden />;
  }
  if (status && /complet|success|done|ok/i.test(status)) {
    return <Check size={14} strokeWidth={1.75} className="shrink-0 text-live" aria-hidden />;
  }
  return <LoaderCircle size={14} strokeWidth={1.75} className="shrink-0 text-fg-muted" aria-hidden />;
}

export default function AgentInspector() {
  const { t } = useTranslation();
  const agent = useAppStore((s) => {
    const id = s.selectedAgentId;
    return id ? s.agents[id] ?? null : null;
  });
  const loadAll = useAppStore((s) => s.loadAll);
  const agentCount = useAppStore((s) => Object.keys(s.agents).length);
  const setConnectOpen = useAppStore((s) => s.setConnectOpen);
  const setSpawnSheet = useAppStore((s) => s.setSpawnSheet);
  const setPage = useAppStore((s) => s.setPage);
  const [steerText, setSteerText] = useState("");
  const [sending, setSending] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const stickRef = useRef(true);
  const [showNew, setShowNew] = useState(false);

  const items = useMemo<TimelineItem[]>(() => {
    if (!agent) return [];
    if (agent.timeline && agent.timeline.length > 0) return agent.timeline;
    // Legacy fallback for snapshots without a timeline (demo/history).
    const out: TimelineItem[] = [];
    if (agent.reasoning) {
      out.push({
        id: "legacy-reasoning",
        kind: "reasoning",
        text: agent.reasoning,
        status: null,
        name: null,
        summary: null,
        at: agent.created_at,
      });
    }
    for (const tool of agent.tool_calls) {
      out.push({
        id: tool.item_id,
        kind: "tool",
        text: "",
        status: tool.status,
        name: tool.name,
        summary: tool.summary,
        at: agent.created_at,
      });
    }
    if (agent.output) {
      out.push({
        id: "legacy-output",
        kind: "output",
        text: agent.output,
        status: null,
        name: null,
        summary: null,
        at: agent.created_at,
      });
    }
    return out;
  }, [agent]);

  // Stick-to-bottom: only follow new output while the user is within
  // 48 px of the end; otherwise offer a jump button (AP-11).
  useEffect(() => {
    stickRef.current = true;
    setShowNew(false);
    const el = scrollRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [agent?.agent_id]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    if (stickRef.current) {
      el.scrollTop = el.scrollHeight;
    } else {
      setShowNew(true);
    }
  }, [items, agent?.output, agent?.reasoning]);

  if (!agent) {
    if (agentCount === 0) {
      return (
        <div className="flex flex-1 items-center justify-center p-8">
          <div className="max-w-sm text-center">
            <h2 className="text-lg font-bold">{t("dashboard.emptyTitle")}</h2>
            <p className="mt-2 text-sm text-zinc-500 dark:text-zinc-400">{t("tree.noAgentsHint")}</p>
            <div className="mt-4 flex flex-col gap-2">
              <button
                type="button"
                onClick={() => setConnectOpen(true)}
                className="rounded-md bg-accent px-4 py-2 text-sm font-medium text-white hover:bg-accent/90"
              >
                {t("header.connectClaude")}
              </button>
              <button
                type="button"
                onClick={() => setSpawnSheet("agent")}
                className="rounded-md border border-zinc-300 px-4 py-2 text-sm font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
              >
                {t("dashboard.startManually")}
              </button>
            </div>
          </div>
        </div>
      );
    }
    return (
      <div className="flex flex-1 items-center justify-center p-8 text-center text-sm text-zinc-500 dark:text-zinc-400">
        {t("inspector.selectAgent")}
      </div>
    );
  }

  const contextPct =
    agent.context_used !== null && agent.context_window !== null && agent.context_window > 0
      ? Math.min(100, Math.round((agent.context_used / agent.context_window) * 100))
      : null;
  const contextFull = contextPct !== null && contextPct > 80;

  const handleSteer = async () => {
    const message = steerText.trim();
    if (!message || sending) return;
    setSending(true);
    setActionError(null);
    try {
      const updated = await steerAgent(agent.agent_id, message);
      useAppStore.setState((s) => ({
        agents: { ...s.agents, [updated.agent_id]: updated },
      }));
      setSteerText("");
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setSending(false);
    }
  };

  const handleStop = async () => {
    setActionError(null);
    try {
      await stopAgent(agent.agent_id);
      await loadAll();
      toast.success(t("common.stopped"));
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    }
  };

  const copyText = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      toast.success(t("dialog.copied"));
    } catch {
      toast.error(t("dialog.copyFailed"));
    }
  };

  const handleOpenWorkspace = () => {
    void openWorkspace(agent.workspace).catch((err) =>
      toast.error(
        t("errors.actionFailed", {
          action: t("inspector.openInExplorer"),
          message: err instanceof Error ? err.message : String(err),
        }),
      ),
    );
  };

  const onScroll = () => {
    const el = scrollRef.current;
    if (!el) return;
    const distance = el.scrollHeight - el.scrollTop - el.clientHeight;
    stickRef.current = distance < 48;
    if (stickRef.current) setShowNew(false);
  };

  const jumpToBottom = () => {
    stickRef.current = true;
    setShowNew(false);
    const el = scrollRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  };

  const isTerminal = ["completed", "failed", "stopped"].includes(agent.status);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="border-b border-border px-4 py-3">
        <div className="flex flex-wrap items-center gap-2">
          <span className="rounded bg-zinc-200 px-2 py-0.5 text-xs font-bold uppercase dark:bg-zinc-700">
            {t(`role.${agent.role}`)}
          </span>
          <StatusPill status={agent.status} />
          <span className="font-medium">{agent.model_id ?? "—"}</span>
          {agent.provider_id ? <MiniBadge>{agent.provider_id}</MiniBadge> : null}
          {agent.reasoning_effort ? <MiniBadge>{agent.reasoning_effort}</MiniBadge> : null}
          <span
            className={`inline-flex items-center gap-1.5 text-sm ${
              agent.permission_mode === "full-access" ? "font-semibold text-danger-text" : ""
            }`}
          >
            {t(`permission.${agent.permission_mode}`)}
            {agent.permission_mode === "full-access" ? (
              <span title={t("permission.fullDesc")}>
                <TriangleAlert size={14} strokeWidth={1.75} aria-label={t("permission.full-access")} />
              </span>
            ) : null}
          </span>
          {!isTerminal ? (
            <button
              type="button"
              onClick={() => void handleStop()}
              className="ml-auto rounded-md bg-danger px-3 py-1.5 text-sm font-medium text-white hover:bg-danger/90"
            >
              {t("inspector.stopAgent")}
            </button>
          ) : null}
        </div>

        <div className="mt-2 flex items-center gap-2 text-sm">
          <span className="shrink-0 text-xs font-semibold text-fg-muted">{t("inspector.workspace")}</span>
          <span className="min-w-0 flex-1 truncate font-mono text-xs" title={agent.workspace}>
            {agent.workspace}
          </span>
          <button
            type="button"
            onClick={handleOpenWorkspace}
            className="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-zinc-300 px-2 py-1 text-xs font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
          >
            <FolderOpen size={14} strokeWidth={1.75} aria-hidden />
            {t("inspector.openInExplorer")}
          </button>
        </div>

        <div className="mt-3 grid gap-3 md:grid-cols-2">
          <div>
            <div className="mb-1 flex items-center justify-between text-xs text-fg-muted">
              <span className="font-semibold">{t("inspector.context")}</span>
              <span className="tabular-nums">
                {formatNumber(agent.context_used, i18n.language)} /{" "}
                {formatNumber(agent.context_window, i18n.language)}
                {contextPct !== null ? ` (${contextPct}%)` : ""}
                {contextFull ? (
                  <span className="ml-2 font-semibold text-danger-text">
                    {t("inspector.contextAlmostFull")}
                  </span>
                ) : null}
              </span>
            </div>
            <div
              className="h-2 overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800"
              role="progressbar"
              aria-valuenow={contextPct ?? 0}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-label={t("inspector.context")}
            >
              <div
                className={`mct-context-bar h-full w-full rounded-full ${
                  contextFull ? "bg-danger" : "bg-accent"
                }`}
                style={{
                  transform: `scaleX(${(contextPct ?? 0) / 100})`,
                  transformOrigin: "left",
                }}
              />
            </div>
          </div>
          <div className="flex items-end gap-4 text-sm tabular-nums">
            <span>
              <span className="text-xs font-semibold text-fg-muted">{t("inspector.inputTokens")}: </span>
              {formatNumber(agent.input_tokens, i18n.language)}
            </span>
            <span>
              <span className="text-xs font-semibold text-fg-muted">{t("inspector.outputTokens")}: </span>
              {formatNumber(agent.output_tokens, i18n.language)}
            </span>
            <span>
              <span className="text-xs font-semibold text-fg-muted">{t("inspector.totalTokens")}: </span>
              {formatNumber(agent.total_tokens, i18n.language)}
            </span>
          </div>
        </div>

        <details className="mt-3 text-sm">
          <summary className="cursor-pointer text-xs font-semibold text-fg-muted">
            {t("inspector.prompt")}
          </summary>
          <div className="mt-1 rounded bg-zinc-50 p-2 dark:bg-zinc-900">
            <p className="whitespace-pre-wrap text-sm">{agent.prompt}</p>
            <button
              type="button"
              onClick={() => void copyText(agent.prompt)}
              className="mt-2 inline-flex items-center gap-1.5 rounded-md border border-zinc-300 px-2 py-1 text-xs font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
            >
              <Copy size={14} strokeWidth={1.75} aria-hidden />
              {t("inspector.copy")}
            </button>
          </div>
        </details>

        <details className="mt-2 text-sm">
          <summary className="cursor-pointer text-xs font-semibold text-fg-muted">
            {t("inspector.details")}
          </summary>
          <div className="mt-1 flex flex-wrap items-center gap-2">
            <span className="text-xs font-semibold text-fg-muted">{t("inspector.session")}:</span>
            <code className="break-all font-mono text-xs">{agent.session_id}</code>
            <button
              type="button"
              onClick={() => void copyText(agent.session_id)}
              aria-label={t("inspector.copy")}
              className="inline-flex items-center gap-1 rounded-md border border-zinc-300 px-1.5 py-1 text-xs hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
            >
              <Copy size={14} strokeWidth={1.75} aria-hidden />
            </button>
            <span className="text-xs text-fg-muted">
              {t("inspector.created")}:{" "}
              {new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "medium" }).format(
                new Date(agent.created_at),
              )}
            </span>
          </div>
        </details>
      </div>

      <div className="relative flex min-h-0 flex-1 flex-col">
        <div
          ref={scrollRef}
          onScroll={onScroll}
          className="nice-scroll min-h-0 flex-1 overflow-y-auto px-4 py-3"
        >
          {agent.result_summary ? (
            <div className="mb-3 rounded-md border border-border bg-zinc-50 px-3 py-2 text-sm dark:bg-zinc-900" role="status">
              <span className="font-semibold">{t("inspector.resultSummary")}: </span>
              {agent.result_summary}
            </div>
          ) : null}
          {agent.error ? (
            <div
              className="mb-3 rounded-md border border-danger/40 bg-danger/10 px-3 py-2 text-sm"
              role="alert"
            >
              <span className="font-semibold text-danger-text">{t("inspector.error")}: </span>
              <span>{agent.error}</span>
              <span className="mt-1 flex flex-wrap items-center gap-2">
                <span>{t("inspector.errorActionHint")}</span>
                <button
                  type="button"
                  onClick={() => setPage("settings")}
                  className="font-semibold text-accent-text underline"
                >
                  {t("nav.settings")}
                </button>
              </span>
            </div>
          ) : null}

          {items.length === 0 ? (
            <p className="text-sm text-fg-muted">—</p>
          ) : (
            <div className="space-y-3">
              {items.map((item) =>
                item.kind === "reasoning" ? (
                  <details key={item.id} className="rounded-md bg-reasoning-bg">
                    <summary className="cursor-pointer px-3 py-2 text-xs font-semibold text-reasoning">
                      {t("inspector.reasoning")} ·{" "}
                      {formatNumber(item.text.length, i18n.language)} {t("inspector.characters")}
                    </summary>
                    <pre className="whitespace-pre-wrap break-words px-3 pb-3 font-mono text-[13px] leading-[1.55] text-reasoning">
                      {item.text}
                    </pre>
                  </details>
                ) : item.kind === "tool" ? (
                  <details key={item.id} className="rounded-md border border-border bg-panel">
                    <summary className="flex cursor-pointer items-center gap-2 px-3 py-2 text-sm">
                      <ToolStatusIcon status={item.status} />
                      <span className="font-mono text-xs font-semibold">{item.name ?? "tool"}</span>
                      {item.summary ? (
                        <span className="min-w-0 flex-1 truncate text-xs text-fg-muted">{item.summary}</span>
                      ) : null}
                      {item.status ? <MiniBadge>{item.status}</MiniBadge> : null}
                    </summary>
                    <div className="px-3 pb-3 text-xs text-fg-muted">
                      {item.summary ?? "—"}
                      {item.text ? <pre className="mt-1 whitespace-pre-wrap font-mono">{item.text}</pre> : null}
                    </div>
                  </details>
                ) : (
                  <div
                    key={item.id}
                    className="whitespace-pre-wrap break-words font-mono text-[13px] leading-[1.55]"
                  >
                    {item.text}
                  </div>
                ),
              )}
            </div>
          )}
        </div>

        {showNew && !stickRef.current ? (
          <button
            type="button"
            onClick={jumpToBottom}
            className="absolute bottom-3 left-1/2 flex -translate-x-1/2 items-center gap-1.5 rounded-full bg-zinc-900 px-3 py-1.5 text-xs font-medium text-white shadow-lg transition-opacity duration-[160ms] dark:bg-zinc-100 dark:text-zinc-900"
          >
            <ArrowDown size={14} strokeWidth={1.75} aria-hidden />
            {t("inspector.newOutput")}
          </button>
        ) : null}
      </div>

      <div className="border-t border-border px-4 py-3">
        {actionError ? (
          <p className="mb-2 rounded bg-danger/10 px-2.5 py-1.5 text-sm text-danger-text" role="alert">
            {actionError}
          </p>
        ) : null}
        <label className="sr-only" htmlFor="steer-input">
          {t("inspector.steerPlaceholder")}
        </label>
        <div className="flex gap-2">
          <textarea
            id="steer-input"
            rows={1}
            value={steerText}
            onChange={(e) => {
              setSteerText(e.target.value);
              const el = e.target;
              el.style.height = "auto";
              el.style.height = `${Math.min(el.scrollHeight, 144)}px`;
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                void handleSteer();
              }
            }}
            placeholder={t("inspector.steerPlaceholder")}
            className="nice-scroll max-h-36 min-w-0 flex-1 resize-none rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm focus:border-accent dark:border-zinc-700 dark:bg-zinc-900"
          />
          <button
            type="button"
            disabled={!steerText.trim() || sending}
            onClick={() => void handleSteer()}
            className="rounded-md bg-accent px-4 py-2 text-sm font-medium text-white hover:bg-accent/90 disabled:cursor-not-allowed disabled:opacity-50"
          >
            {t("inspector.steerSend")}
          </button>
        </div>
        <p className="mt-1.5 text-xs text-fg-muted">{t("inspector.steerHint")}</p>
      </div>
    </div>
  );
}
