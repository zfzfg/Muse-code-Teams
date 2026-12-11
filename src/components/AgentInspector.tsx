import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast, useAppStore } from "../stores/useAppStore";
import { ChevronDown, ChevronRight, TriangleAlert } from "lucide-react";
import { steerAgent, stopAgent } from "../lib/tauri";
import { MiniBadge, StatusPill } from "./badges";

function formatNumber(value: number | null): string {
  return value === null ? "—" : new Intl.NumberFormat().format(value);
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
  const [steerText, setSteerText] = useState("");
  const [sending, setSending] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [reasoningOpen, setReasoningOpen] = useState(true);
  const outputRef = useRef<HTMLPreElement>(null);

  useEffect(() => {
    const el = outputRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [agent?.output, agent?.agent_id]);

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

  const isTerminal = ["completed", "failed", "stopped"].includes(agent.status);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="border-b border-zinc-200 px-4 py-3 dark:border-zinc-800">
        <div className="flex flex-wrap items-center gap-2">
          <span className="rounded bg-zinc-200 px-2 py-0.5 text-xs font-bold uppercase dark:bg-zinc-700">
            {t(`role.${agent.role}`)}
          </span>
          <StatusPill status={agent.status} />
          <span className="font-mono text-xs text-fg-muted">{agent.session_id}</span>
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

        <dl className="mt-3 grid grid-cols-2 gap-x-6 gap-y-2 text-sm md:grid-cols-3">
          <div>
            <dt className="text-xs uppercase tracking-wide text-fg-muted">{t("inspector.model")}</dt>
            <dd className="flex items-center gap-1.5">
              <span className="font-medium">{agent.model_id ?? "—"}</span>
              {agent.provider_id ? <MiniBadge>{agent.provider_id}</MiniBadge> : null}
            </dd>
          </div>
          <div>
            <dt className="text-xs uppercase tracking-wide text-fg-muted">{t("inspector.effort")}</dt>
            <dd>{agent.reasoning_effort ?? "—"}</dd>
          </div>
          <div>
            <dt className="text-xs uppercase tracking-wide text-fg-muted">{t("inspector.permission")}</dt>
            <dd className="flex items-center gap-1.5">
              <span className={agent.permission_mode === "full-access" ? "font-semibold text-danger-text" : ""}>
                {t(`permission.${agent.permission_mode}`)}
              </span>
              {agent.permission_mode === "full-access" ? (
                <span title={t("permission.fullDesc")} className="text-danger-text">
                  <TriangleAlert size={14} strokeWidth={1.75} aria-label={t("permission.full-access")} />
                </span>
              ) : null}
            </dd>
          </div>
          <div className="md:col-span-2">
            <dt className="text-xs uppercase tracking-wide text-fg-muted">{t("inspector.workspace")}</dt>
            <dd className="truncate font-mono text-xs" title={agent.workspace}>{agent.workspace}</dd>
          </div>
          <div>
            <dt className="text-xs uppercase tracking-wide text-fg-muted">{t("inspector.created")}</dt>
            <dd className="text-xs">{new Date(agent.created_at).toLocaleString()}</dd>
          </div>
        </dl>

        <div className="mt-3 grid gap-3 md:grid-cols-2">
          <div>
            <div className="mb-1 flex items-center justify-between text-xs text-zinc-500 dark:text-fg-muted">
              <span className="font-semibold uppercase tracking-wide">{t("inspector.context")}</span>
              <span>
                {formatNumber(agent.context_used)} / {formatNumber(agent.context_window)}
                {contextPct !== null ? ` (${contextPct}%)` : ""}
              </span>
            </div>
            <div
              className="h-2 overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800"
              role="progressbar"
              aria-valuenow={contextPct ?? 0}
              aria-valuemin={0}
              aria-valuemax={100}
            >
              <div
                className={`mct-context-bar h-full w-full rounded-full ${
                  contextPct !== null && contextPct > 80
                    ? "bg-danger"
                    : "bg-accent"
                }`}
                style={{
                  transform: `scaleX(${(contextPct ?? 0) / 100})`,
                  transformOrigin: "left",
                }}
              />
            </div>
          </div>
          <div className="flex items-end gap-4 text-sm">
            <span>
              <span className="text-xs uppercase tracking-wide text-fg-muted">{t("inspector.inputTokens")}: </span>
              {formatNumber(agent.input_tokens)}
            </span>
            <span>
              <span className="text-xs uppercase tracking-wide text-fg-muted">{t("inspector.outputTokens")}: </span>
              {formatNumber(agent.output_tokens)}
            </span>
            <span>
              <span className="text-xs uppercase tracking-wide text-fg-muted">{t("inspector.totalTokens")}: </span>
              {formatNumber(agent.total_tokens)}
            </span>
          </div>
        </div>

        <details className="mt-3 text-sm">
          <summary className="cursor-pointer text-xs font-semibold uppercase tracking-wide text-fg-muted">
            {t("inspector.prompt")}
          </summary>
          <p className="mt-1 whitespace-pre-wrap rounded bg-zinc-50 p-2 text-sm dark:bg-zinc-900">{agent.prompt}</p>
        </details>

        {agent.error ? (
          <div className="mt-3 rounded-md border border-red-300 bg-red-50 px-3 py-2 text-sm text-red-800 dark:border-red-900 dark:bg-red-950/60 dark:text-red-200" role="alert">
            <span className="font-semibold">{t("inspector.error")}: </span>
            {agent.error}
          </div>
        ) : null}
        {agent.result_summary ? (
          <div className="mt-3 rounded-md border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm dark:border-zinc-800 dark:bg-zinc-900">
            <span className="font-semibold">{t("inspector.resultSummary")}: </span>
            {agent.result_summary}
          </div>
        ) : null}
      </div>

      <div className="nice-scroll min-h-0 flex-1 overflow-y-auto px-4 py-3">
        {agent.reasoning ? (
          <div className="mb-4">
            <button
              type="button"
              onClick={() => setReasoningOpen((v) => !v)}
              aria-expanded={reasoningOpen}
              className="text-xs font-semibold uppercase tracking-wide text-fg-muted hover:text-zinc-600 dark:hover:text-zinc-300"
            >
              {reasoningOpen ? <ChevronDown size={14} strokeWidth={1.75} aria-hidden className="inline" /> : <ChevronRight size={14} strokeWidth={1.75} aria-hidden className="inline" />} {t("inspector.reasoning")}
            </button>
            {reasoningOpen ? (
              <pre className="mt-1 whitespace-pre-wrap rounded-md bg-reasoning-bg p-3 font-mono text-xs leading-relaxed text-reasoning">
                {agent.reasoning}
              </pre>
            ) : null}
          </div>
        ) : null}

        <h3 className="mb-1 text-xs font-semibold uppercase tracking-wide text-fg-muted">
          {t("inspector.output")}
        </h3>
        <pre
          ref={outputRef}
          className="nice-scroll max-h-[45vh] overflow-y-auto whitespace-pre-wrap rounded-md bg-zinc-50 p-3 font-mono text-[13px] leading-relaxed dark:bg-zinc-900"
        >
          {agent.output || "—"}
        </pre>

        <h3 className="mb-1 mt-4 text-xs font-semibold uppercase tracking-wide text-fg-muted">
          {t("inspector.toolCalls")}
        </h3>
        {agent.tool_calls.length === 0 ? (
          <p className="text-sm text-zinc-500 dark:text-fg-muted">{t("inspector.noToolCalls")}</p>
        ) : (
          <ul className="space-y-1.5">
            {agent.tool_calls.map((tool) => (
              <li
                key={tool.item_id}
                className="flex items-center gap-2 rounded-md border border-zinc-200 bg-white px-2.5 py-1.5 text-sm dark:border-zinc-800 dark:bg-zinc-900"
              >
                <span className="font-mono text-xs font-semibold">{tool.name ?? "tool"}</span>
                {tool.status ? <MiniBadge>{tool.status}</MiniBadge> : null}
                {tool.summary ? <span className="truncate text-xs text-zinc-500 dark:text-fg-muted">{tool.summary}</span> : null}
              </li>
            ))}
          </ul>
        )}
      </div>

      <div className="border-t border-zinc-200 px-4 py-3 dark:border-zinc-800">
        {actionError ? (
          <p className="mb-2 rounded bg-red-50 px-2.5 py-1.5 text-sm text-danger-text dark:bg-red-950/60 dark:text-danger-text" role="alert">
            {actionError}
          </p>
        ) : null}
        <label className="sr-only" htmlFor="steer-input">{t("inspector.steerPlaceholder")}</label>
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
              // Enter sends, Shift+Enter inserts a newline.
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
