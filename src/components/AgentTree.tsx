import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../stores/useAppStore";
import type { AgentSnapshot } from "../types/api";
import { stopAgent } from "../lib/tauri";
import { MiniBadge, shortId, STATUS_DOT } from "./badges";

function isLive(agent: AgentSnapshot) {
  return agent.status === "running" || agent.status === "starting" || agent.status.startsWith("waiting");
}

function AgentRow({
  agent,
  depth,
  expanded,
  onToggle,
  children,
}: {
  agent: AgentSnapshot;
  depth: number;
  expanded: boolean;
  onToggle: (id: string) => void;
  children?: React.ReactNode;
}) {
  const { t } = useTranslation();
  const selectedAgentId = useAppStore((s) => s.selectedAgentId);
  const selectAgent = useAppStore((s) => s.selectAgent);
  const loadAll = useAppStore((s) => s.loadAll);
  const selected = selectedAgentId === agent.agent_id;
  const hasChildren = !!children;

  return (
    <div>
      <div
        className={`group flex w-full items-center gap-1.5 rounded-md px-2 py-1.5 text-left text-sm ${
          selected
            ? "bg-sky-100 dark:bg-sky-900/50"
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
            {expanded ? "▾" : "▸"}
          </button>
        ) : (
          <span className="w-5 shrink-0" aria-hidden />
        )}
        <button
          type="button"
          onClick={() => selectAgent(agent.agent_id)}
          className="flex min-w-0 flex-1 items-center gap-2"
          aria-current={selected ? "true" : undefined}
        >
          <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${STATUS_DOT[agent.status]}`} aria-hidden />
          <span className="shrink-0 rounded bg-zinc-200 px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-wide dark:bg-zinc-700">
            {t(`role.${agent.role}`)}
          </span>
          <span className="truncate font-medium">{agent.model_id ?? shortId(agent.agent_id)}</span>
          {agent.reasoning_effort ? <MiniBadge>{agent.reasoning_effort}</MiniBadge> : null}
          <span className="truncate text-xs text-zinc-500 dark:text-zinc-400">{t(`status.${agent.status}`)}</span>
        </button>
        {isLive(agent) ? (
          <button
            type="button"
            title={t("tree.stop")}
            aria-label={`${t("tree.stop")} ${shortId(agent.agent_id)}`}
            onClick={() => void stopAgent(agent.agent_id).then(() => loadAll()).catch(() => {})}
            className="shrink-0 rounded px-1.5 py-0.5 text-xs font-bold text-red-600 opacity-0 hover:bg-red-100 group-hover:opacity-100 dark:text-red-400 dark:hover:bg-red-950"
          >
            ■
          </button>
        ) : null}
      </div>
      {expanded && hasChildren ? <div className="ml-1 border-l border-zinc-200 dark:border-zinc-800">{children}</div> : null}
    </div>
  );
}

export default function AgentTree() {
  const { t } = useTranslation();
  const teams = useAppStore((s) => s.teams);
  const agents = useAppStore((s) => s.agents);
  const mcpPort = useAppStore((s) => s.mcpPort);
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());

  const toggle = (id: string) =>
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const byId = agents;
  const childrenOf = useMemo(() => {
    const map = new Map<string, AgentSnapshot[]>();
    for (const agent of Object.values(agents)) {
      if (agent.parent_agent_id) {
        const list = map.get(agent.parent_agent_id) ?? [];
        list.push(agent);
        map.set(agent.parent_agent_id, list);
      }
    }
    return map;
  }, [agents]);

  const renderAgent = (agent: AgentSnapshot, depth: number): React.ReactNode => {
    const kids = childrenOf.get(agent.agent_id) ?? [];
    return (
      <AgentRow key={agent.agent_id} agent={agent} depth={depth} expanded={!collapsed.has(agent.agent_id)} onToggle={toggle}>
        {kids.map((kid) => renderAgent(kid, depth + 1))}
      </AgentRow>
    );
  };

  const allAgents = Object.values(byId);
  const hasAny = allAgents.length > 0;
  const orphanAgents = allAgents.filter((a) => !teams.some((team) => team.id === a.team_id));

  return (
    <section aria-label={t("tree.teams")} className="flex min-h-0 flex-1 flex-col">
      <h2 className="px-3 pb-1 pt-2 text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
        {t("tree.teams")}
      </h2>
      <div className="nice-scroll min-h-0 flex-1 overflow-y-auto px-2 pb-2">
        <div className="mb-2 rounded-md border border-dashed border-zinc-300 px-3 py-2 text-sm dark:border-zinc-700">
          <span className="mr-2 inline-block h-2.5 w-2.5 rounded-full bg-sky-500" aria-hidden />
          <span className="font-medium">{t("tree.externalClient")}</span>
          <span className="ml-2 text-xs text-zinc-500 dark:text-zinc-400">{`127.0.0.1:${mcpPort}/mcp`}</span>
        </div>

        {!hasAny ? (
          <div className="px-3 py-6 text-center">
            <p className="text-sm text-zinc-500 dark:text-zinc-400">{t("tree.noAgents")}</p>
            <p className="mt-1 text-xs text-zinc-400 dark:text-zinc-500">{t("tree.noAgentsHint")}</p>
          </div>
        ) : null}

        {teams.map((team) => {
          const teamAgents = allAgents.filter((a) => a.team_id === team.id);
          const teamOrchestrators = teamAgents.filter((a) => a.role === "orchestrator");
          // Workers render nested under their parent; workers whose
          // parent is missing render as standalone roots.
          const visibleStandalone = teamAgents.filter(
            (a) => a.role !== "orchestrator" && (!a.parent_agent_id || !byId[a.parent_agent_id]),
          );
          return (
            <div key={team.id} className="mb-3">
              <div className="px-2 py-1">
                <span className="text-sm font-semibold">{team.name}</span>
                <span className="ml-2 truncate text-xs text-zinc-500 dark:text-zinc-400" title={team.workspace}>
                  {team.workspace}
                </span>
                <span className="ml-2">
                  <MiniBadge>{t(`permission.${team.permission_mode}`)}</MiniBadge>
                </span>
              </div>
              {teamOrchestrators.map((agent) => renderAgent(agent, 0))}
              {visibleStandalone.map((agent) => renderAgent(agent, 0))}
            </div>
          );
        })}

        {orphanAgents.map((agent) => renderAgent(agent, 0))}
      </div>
    </section>
  );
}
