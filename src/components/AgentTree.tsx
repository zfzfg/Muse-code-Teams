import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useShallow } from "zustand/react/shallow";
import { toast, useAppStore } from "../stores/useAppStore";
import type { AgentRole, AgentStatus, PermissionMode } from "../types/api";
import { clearHistory, stopAgent } from "../lib/tauri";
import { MiniBadge, shortId, StatusIcon } from "./badges";
import ActivityIndicator, { useLastActivityLabel } from "./ActivityIndicator";
import ConfirmDialog from "./ConfirmDialog";
import { ChevronDown, ChevronRight, Square, TriangleAlert } from "lucide-react";

interface AgentMeta {
  agent_id: string;
  team_id: string;
  role: AgentRole;
  status: AgentStatus;
  model_id: string | null;
  reasoning_effort: string | null;
  permission_mode: PermissionMode;
  parent_agent_id: string | null;
  historical: boolean;
}

function isLive(meta: AgentMeta) {
  return meta.status === "running" || meta.status === "starting" || meta.status.startsWith("waiting");
}

function AgentRow({
  agentId,
  depth,
  expanded,
  onToggle,
  children,
  tabIndex,
  onRowFocus,
}: {
  agentId: string;
  depth: number;
  expanded: boolean;
  onToggle: (id: string) => void;
  children?: React.ReactNode;
  tabIndex: number;
  onRowFocus: (id: string) => void;
}) {
  const { t } = useTranslation();
  const selectedAgentId = useAppStore((s) => s.selectedAgentId);
  const selectAgent = useAppStore((s) => s.selectAgent);
  const loadAll = useAppStore((s) => s.loadAll);
  const setApprovalsOpen = useAppStore((s) => s.setApprovalsOpen);
  // Narrow selection: output/reasoning changes (token deltas) do not
  // re-render this row; only displayed metadata does.
  const agent = useAppStore(
    useShallow((s): AgentMeta | null => {
      const a = s.agents[agentId];
      if (!a) return null;
      return {
        agent_id: a.agent_id,
        team_id: a.team_id,
        role: a.role,
        status: a.status,
        model_id: a.model_id,
        reasoning_effort: a.reasoning_effort,
        permission_mode: a.permission_mode,
        parent_agent_id: a.parent_agent_id,
        historical: a.historical ?? false,
      };
    }),
  );
  const activityLabel = useLastActivityLabel(agentId);
  if (!agent) return null;
  const selected = selectedAgentId === agent.agent_id;
  const hasChildren = !!children;

  return (
    <div>
      {activityLabel ? (
        <span id={`activity-label-${agent.agent_id}`} className="sr-only">
          {activityLabel}
        </span>
      ) : null}
      <div
        role="treeitem"
        aria-level={depth + 1}
        aria-expanded={hasChildren ? expanded : undefined}
        aria-selected={selected}
        tabIndex={tabIndex}
        data-tree-agent={agent.agent_id}
        onFocus={() => onRowFocus(agent.agent_id)}
        className={`group flex w-full items-center gap-1.5 rounded-md px-2 py-1.5 text-left text-sm ${
          selected
            ? "bg-accent/10"
            : "hover:bg-zinc-100 dark:hover:bg-zinc-800/70"
        }`}
        style={{ marginLeft: depth * 16 }}
      >
        {hasChildren ? (
          <button
            type="button"
            aria-label={expanded ? t("tree.collapse") : t("tree.expand")}
            aria-expanded={expanded}
            onClick={() => onToggle(agent.agent_id)}
            className="w-5 shrink-0 rounded text-zinc-500 hover:bg-zinc-200 dark:hover:bg-zinc-700"
          >
            {expanded ? <ChevronDown size={14} strokeWidth={1.75} aria-hidden /> : <ChevronRight size={14} strokeWidth={1.75} aria-hidden />}
          </button>
        ) : (
          <span className="w-5 shrink-0" aria-hidden />
        )}
        <button
          type="button"
          onClick={() => selectAgent(agent.agent_id)}
          className="flex min-w-0 flex-1 items-center gap-2"
          aria-current={selected ? "true" : undefined}
          aria-describedby={activityLabel ? `activity-label-${agent.agent_id}` : undefined}
        >
          <StatusIcon status={agent.status} size={14} />
          <span className="shrink-0 rounded bg-zinc-200 px-1.5 py-0.5 text-xs font-bold uppercase tracking-wide dark:bg-zinc-700">
            {t(`role.${agent.role}`)}
          </span>
          <span className="truncate font-medium">{agent.model_id ?? shortId(agent.agent_id)}</span>
          {agent.reasoning_effort ? <MiniBadge>{agent.reasoning_effort}</MiniBadge> : null}
          {agent.permission_mode === "full-access" ? (
            <span title={t("permission.fullDesc")} className="shrink-0 text-danger-text">
              <TriangleAlert size={14} strokeWidth={1.75} aria-label={t("permission.full-access")} />
            </span>
          ) : null}
          <span className="truncate text-xs text-zinc-500 dark:text-fg-muted">{t(`status.${agent.status}`)}</span>
        </button>
        {isLive(agent) ? <ActivityIndicator agentId={agent.agent_id} /> : null}
        {agent.status === "waiting_approval" || agent.status === "waiting_input" ? (
          <button
            type="button"
            onClick={() => setApprovalsOpen(true)}
            className="shrink-0 rounded bg-attention px-1.5 py-0.5 text-xs font-bold text-attention-fg"
          >
            {t("tree.checkApproval")}
          </button>
        ) : null}
        {isLive(agent) ? (
          <button
            type="button"
            title={t("tree.stop")}
            aria-label={`${t("tree.stop")} ${shortId(agent.agent_id)}`}
            onClick={() =>
              void stopAgent(agent.agent_id)
                .then(() => {
                  void loadAll();
                  toast.success(t("common.stopped"));
                })
                .catch((err) =>
                  toast.error(
                    t("errors.actionFailed", {
                      action: t("errors.stopAgent"),
                      message: err instanceof Error ? err.message : String(err),
                    }),
                  ),
                )
            }
            className="shrink-0 rounded px-1.5 py-0.5 text-xs font-bold text-danger-text opacity-0 hover:bg-danger/10 group-focus-within:opacity-100 group-hover:opacity-100 focus-visible:opacity-100 dark:text-danger-text"
          >
            <Square size={12} strokeWidth={1.75} className="fill-current" aria-hidden />
          </button>
        ) : null}
      </div>
      {expanded && hasChildren ? (
        <div className="ml-1 border-l border-fg-muted/40">{children}</div>
      ) : null}
    </div>
  );
}

export default function AgentTree() {
  const { t } = useTranslation();
  const teams = useAppStore((s) => s.teams);
  const mcpPort = useAppStore((s) => s.mcpPort);
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [focusedId, setFocusedId] = useState<string | null>(null);
  const [stopConfirmId, setStopConfirmId] = useState<string | null>(null);
  const selectedAgentId = useAppStore((s) => s.selectedAgentId);
  const selectAgent = useAppStore((s) => s.selectAgent);

  // Metadata-only subscription: the key changes on status/model/etc.
  // changes, but not when output text streams in via deltas.
  const metaKey = useAppStore((s) =>
    Object.values(s.agents)
      .map((a) =>
        [
          a.agent_id,
          a.team_id,
          a.role,
          a.status,
          a.model_id ?? "",
          a.reasoning_effort ?? "",
          a.parent_agent_id ?? "",
          a.permission_mode,
          a.historical ? "1" : "0",
        ].join("|"),
      )
      .join("\n"),
  );

  const toggle = (id: string) =>
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const metas = useMemo<AgentMeta[]>(() => {
    if (!metaKey) return [];
    return metaKey.split("\n").map((line) => {
      const [agent_id, team_id, role, status, model_id, reasoning_effort, parent_agent_id, permission_mode, historical] =
        line.split("|");
      return {
        agent_id,
        team_id,
        role: role as AgentRole,
        status: status as AgentStatus,
        model_id: model_id || null,
        reasoning_effort: reasoning_effort || null,
        parent_agent_id: parent_agent_id || null,
        permission_mode: permission_mode as PermissionMode,
        historical: historical === "1",
      };
    });
  }, [metaKey]);

  const byId = useMemo(() => new Set(metas.map((m) => m.agent_id)), [metas]);

  const childrenOf = useMemo(() => {
    const map = new Map<string, AgentMeta[]>();
    for (const meta of metas) {
      if (meta.parent_agent_id) {
        const list = map.get(meta.parent_agent_id) ?? [];
        list.push(meta);
        map.set(meta.parent_agent_id, list);
      }
    }
    return map;
  }, [metas]);

  interface FlatItem {
    id: string;
    parent: string | null;
    hasChildren: boolean;
  }

  const flatVisible = useMemo<FlatItem[]>(() => {
    const out: FlatItem[] = [];
    const seen = new Set<string>();
    const walk = (meta: AgentMeta) => {
      if (seen.has(meta.agent_id)) return;
      seen.add(meta.agent_id);
      const kids = childrenOf.get(meta.agent_id) ?? [];
      out.push({ id: meta.agent_id, parent: meta.parent_agent_id, hasChildren: kids.length > 0 });
      if (!collapsed.has(meta.agent_id)) kids.forEach(walk);
    };
    const live = metas.filter((a) => !a.historical);
    for (const team of teams) {
      const teamAgents = live.filter((a) => a.team_id === team.id);
      teamAgents
        .filter((a) => a.role === "orchestrator")
        .forEach(walk);
      teamAgents
        .filter((a) => a.role !== "orchestrator" && (!a.parent_agent_id || !byId.has(a.parent_agent_id)))
        .forEach(walk);
    }
    live
      .filter((a) => !teams.some((team) => team.id === a.team_id))
      .forEach(walk);
    return out;
  }, [childrenOf, collapsed, metas, teams, byId]);

  const effectiveFocusId =
    focusedId && flatVisible.some((f) => f.id === focusedId)
      ? focusedId
      : selectedAgentId && flatVisible.some((f) => f.id === selectedAgentId)
        ? selectedAgentId
        : (flatVisible[0]?.id ?? null);

  const focusAgent = (id: string) => {
    setFocusedId(id);
    requestAnimationFrame(() => {
      document
        .querySelector<HTMLElement>(`[data-tree-agent="${CSS.escape(id)}"]`)
        ?.focus();
    });
  };

  const onTreeKeyDown = (e: React.KeyboardEvent) => {
    const target = e.target as HTMLElement;
    const onRow = target.dataset.treeAgent !== undefined;
    const currentId = effectiveFocusId;
    if (!currentId) return;
    const index = flatVisible.findIndex((f) => f.id === currentId);
    const item = flatVisible[index];
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        if (index < flatVisible.length - 1) focusAgent(flatVisible[index + 1].id);
        break;
      case "ArrowUp":
        e.preventDefault();
        if (index > 0) focusAgent(flatVisible[index - 1].id);
        break;
      case "ArrowRight":
        e.preventDefault();
        if (item?.hasChildren && collapsed.has(currentId)) toggle(currentId);
        else if (item?.hasChildren && index < flatVisible.length - 1) {
          focusAgent(flatVisible[index + 1].id);
        }
        break;
      case "ArrowLeft":
        e.preventDefault();
        if (item?.hasChildren && !collapsed.has(currentId)) toggle(currentId);
        else if (item?.parent && flatVisible.some((f) => f.id === item.parent)) {
          focusAgent(item.parent);
        }
        break;
      case "Enter":
        if (onRow) {
          e.preventDefault();
          selectAgent(currentId);
        }
        break;
      case "Delete":
      case "Del": {
        e.preventDefault();
        const meta = metas.find((m) => m.agent_id === currentId);
        if (meta && isLive(meta)) setStopConfirmId(currentId);
        break;
      }
      default:
        break;
    }
  };

  const renderAgent = (meta: AgentMeta, depth: number): React.ReactNode => {
    const kids = childrenOf.get(meta.agent_id) ?? [];
    return (
      <AgentRow
        key={meta.agent_id}
        agentId={meta.agent_id}
        depth={depth}
        expanded={!collapsed.has(meta.agent_id)}
        onToggle={toggle}
        tabIndex={effectiveFocusId === meta.agent_id ? 0 : -1}
        onRowFocus={setFocusedId}
      >
        {kids.map((kid) => (
          <div key={kid.agent_id} className="relative">
            {kid.status === "running" ? (
              <span className="absolute inset-y-0 left-0 w-px bg-live/70" aria-hidden />
            ) : null}
            {renderAgent(kid, depth + 1)}
          </div>
        ))}
      </AgentRow>
    );
  };

  const liveMetas = metas.filter((a) => !a.historical);
  const historyMetas = metas.filter((a) => a.historical);
  const hasAny = liveMetas.length > 0;
  const orphanAgents = liveMetas.filter((a) => !teams.some((team) => team.id === a.team_id));

  return (
    <section aria-label={t("tree.teams")} className="flex min-h-0 flex-1 flex-col">
      <div
        role="tree"
        tabIndex={-1}
        aria-label={t("tree.teams")}
        onKeyDown={onTreeKeyDown}
        className="nice-scroll min-h-0 flex-1 overflow-y-auto overflow-x-hidden px-2 pb-2"
      >
        <div className="mb-2 rounded-md border border-dashed border-zinc-300 px-3 py-2 text-sm dark:border-zinc-700">
          <span className="mr-2 inline-block h-2.5 w-2.5 rounded-full bg-accent" aria-hidden />
          <span className="font-medium">{t("tree.externalClient")}</span>
          <span className="ml-2 text-xs text-zinc-500 dark:text-fg-muted">{`127.0.0.1:${mcpPort}/mcp`}</span>
        </div>

        {!hasAny ? (
          <div className="px-3 py-6 text-center">
            <p className="text-sm text-zinc-500 dark:text-fg-muted">{t("tree.noAgents")}</p>
            <p className="mt-1 text-xs text-fg-muted dark:text-zinc-500">{t("tree.noAgentsHint")}</p>
          </div>
        ) : null}

        {teams.map((team) => {
          const teamAgents = liveMetas.filter((a) => a.team_id === team.id);
          const teamOrchestrators = teamAgents.filter((a) => a.role === "orchestrator");
          const visibleStandalone = teamAgents.filter(
            (a) => a.role !== "orchestrator" && (!a.parent_agent_id || !byId.has(a.parent_agent_id)),
          );
          return (
            <div key={team.id} className="mb-3">
              <div className="px-2 py-1">
                <span className="text-sm font-semibold">{team.name}</span>
                <span className="ml-2 truncate text-xs text-zinc-500 dark:text-fg-muted" title={team.workspace}>
                  {team.workspace}
                </span>
                <span className="ml-2">
                  <MiniBadge>{t(`permission.${team.permission_mode}`)}</MiniBadge>
                </span>
              </div>
              {teamOrchestrators.map((meta) => renderAgent(meta, 0))}
              {visibleStandalone.map((meta) => renderAgent(meta, 0))}
            </div>
          );
        })}

        {orphanAgents.map((meta) => renderAgent(meta, 0))}

        {historyMetas.length > 0 ? (
          <div className="mt-2">
            <div className="flex items-start justify-between px-2">
              <details className="min-w-0 flex-1">
                <summary className="cursor-pointer text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
                  {t("tree.history")} ({historyMetas.length})
                </summary>
                <div className="mt-1">
                  {historyMetas.map((meta) => renderAgent(meta, 0))}
                </div>
              </details>
              <button
                type="button"
                onClick={() => {
                  void clearHistory()
                    .then(() => useAppStore.getState().loadAll())
                    .catch((err) =>
                      toast.error(
                        t("errors.actionFailed", {
                          action: t("tree.clearHistory"),
                          message: err instanceof Error ? err.message : String(err),
                        }),
                      ),
                    );
                }}
                className="rounded px-1.5 py-0.5 text-xs font-medium text-danger-text hover:bg-danger/10"
              >
                {t("tree.clearHistory")}
              </button>
            </div>
          </div>
        ) : null}
      </div>
      <ConfirmDialog
        open={stopConfirmId !== null}
        title={t("tree.stopConfirmTitle")}
        message={t("tree.stopConfirmMessage")}
        confirmLabel={t("tree.stop")}
        onClose={() => setStopConfirmId(null)}
        onConfirm={() => {
          const id = stopConfirmId;
          setStopConfirmId(null);
          if (!id) return;
          void stopAgent(id)
            .then(() => {
              void useAppStore.getState().loadAll();
              toast.success(t("common.stopped"));
            })
            .catch((err) =>
              toast.error(
                t("errors.actionFailed", {
                  action: t("errors.stopAgent"),
                  message: err instanceof Error ? err.message : String(err),
                }),
              ),
            );
        }}
      />
    </section>
  );
}
