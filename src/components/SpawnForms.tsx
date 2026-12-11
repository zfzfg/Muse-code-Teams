import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../stores/useAppStore";
import { delegateOrchestrationUi, spawnAgentUi } from "../lib/tauri";
import type { PermissionMode } from "../types/api";
import { TriangleAlert } from "lucide-react";

const EFFORTS = ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"] as const;
const PERMISSIONS: PermissionMode[] = ["supervised", "auto", "full-access"];

export function PermissionRadio({
  value,
  onChange,
  name,
}: {
  value: PermissionMode;
  onChange: (mode: PermissionMode) => void;
  name: string;
}) {
  const { t } = useTranslation();
  return (
    <fieldset>
      <legend className="text-xs font-semibold text-fg-muted">{t("spawn.permission")}</legend>
      <div className="mt-1.5 space-y-1.5">
        {PERMISSIONS.map((option) => {
          const isFull = option === "full-access";
          return (
            <label
              key={option}
              className={`flex cursor-pointer items-start gap-2 rounded-md border px-2.5 py-1.5 text-sm ${
                value === option
                  ? "border-accent bg-accent/10"
                  : "border-zinc-300 hover:bg-zinc-50 dark:border-zinc-700 dark:hover:bg-zinc-800/60"
              }`}
            >
              <input
                type="radio"
                name={name}
                value={option}
                checked={value === option}
                onChange={() => onChange(option)}
                className="mt-0.5"
              />
              <span className="min-w-0">
                <span
                  className={`flex items-center gap-1.5 font-medium ${
                    isFull ? "font-semibold text-danger-text" : ""
                  }`}
                >
                  {t(`permission.${option}`)}
                  {isFull ? (
                    <TriangleAlert size={16} strokeWidth={1.75} className="shrink-0" aria-hidden />
                  ) : null}
                </span>
                <span className="block text-xs text-fg-muted">{t(`permission.${option}Desc` as "permission.supervisedDesc")}</span>
              </span>
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}

const inputCls =
  "w-full rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-sm focus:border-accent dark:border-zinc-700 dark:bg-zinc-900";
const labelCls = "block text-xs font-semibold uppercase tracking-wide text-fg-muted";

function ModelSelect({
  value,
  onChange,
  models,
  supportedEfforts,
}: {
  value: string;
  onChange: (modelId: string) => void;
  models: ReturnType<typeof useAppStore.getState>["models"];
  supportedEfforts: (modelId: string) => string[];
}) {
  const { t } = useTranslation();
  const refreshModels = useAppStore((s) => s.refreshModels);
  return (
    <div>
      <label className={labelCls} htmlFor="spawn-model">{t("spawn.model")}</label>
      <div className="flex gap-1.5">
        <select
          id="spawn-model"
          value={value}
          onChange={(e) => onChange(e.target.value)}
          className={inputCls}
        >
          <option value="">{t("spawn.modelDefault")}</option>
          {models.map((model) => (
            <option key={`${model.providerId ?? ""}/${model.profileId ?? ""}/${model.modelId}`} value={model.modelId}>
              {model.displayLabel ?? model.modelId}
              {supportedEfforts(model.modelId).length === 0 ? "" : ""}
            </option>
          ))}
        </select>
        <button
          type="button"
          title={t("spawn.refreshModels")}
          aria-label={t("spawn.refreshModels")}
          onClick={() => void refreshModels(true)}
          className="shrink-0 rounded-md border border-zinc-300 px-2 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
        >
          ↻
        </button>
      </div>
    </div>
  );
}

export function SpawnAgentForm() {
  const { t } = useTranslation();
  const teams = useAppStore((s) => s.teams);
  const models = useAppStore((s) => s.models);
  const settings = useAppStore((s) => s.settings);
  const loadAll = useAppStore((s) => s.loadAll);
  const selectAgent = useAppStore((s) => s.selectAgent);
  const [prompt, setPrompt] = useState("");
  const [workspace, setWorkspace] = useState("");
  const [teamId, setTeamId] = useState("");
  const [model, setModel] = useState("");
  const [effort, setEffort] = useState<string>("high");
  const [permission, setPermission] = useState<PermissionMode>(
    (settings?.default_permission_mode as PermissionMode) ?? "supervised",
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const supportedEfforts = (modelId: string): string[] => {
    const found = models.find((m) => m.modelId === modelId);
    if (!found) return [...EFFORTS];
    if (found.variants) return found.variants;
    return EFFORTS.filter((e) => !(found.providerId === "meta" && e === "none"));
  };

  const submit = async () => {
    const ws = workspace.trim() || teams.find((team) => team.id === teamId)?.workspace || "";
    if (!prompt.trim() || !ws) {
      setError(t("spawn.startAgent") + ": " + t("spawn.workspace"));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const selectedModel = models.find((m) => m.modelId === model);
      const agent = await spawnAgentUi({
        prompt: prompt.trim(),
        workspace: ws,
        team_id: teamId || null,
        model: model || null,
        provider: selectedModel?.providerId ?? null,
        reasoning_effort: effort,
        permission_mode: permission,
      });
      selectAgent(agent.agent_id);
      setPrompt("");
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      className="space-y-2.5 border-t border-zinc-200 p-3 dark:border-zinc-800"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <h3 className="text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-fg-muted">
        {t("spawn.title")}
      </h3>
      <div>
        <label className={labelCls} htmlFor="spawn-prompt">{t("spawn.prompt")}</label>
        <textarea
          id="spawn-prompt"
          value={prompt}
          onChange={(e) => setPrompt(e.target.value)}
          placeholder={t("spawn.promptPlaceholder")}
          rows={3}
          className={`${inputCls} resize-y`}
        />
      </div>
      <div>
        <label className={labelCls} htmlFor="spawn-workspace">{t("spawn.workspace")}</label>
        <input
          id="spawn-workspace"
          type="text"
          value={workspace}
          onChange={(e) => setWorkspace(e.target.value)}
          placeholder={t("spawn.workspacePlaceholder")}
          className={inputCls}
        />
      </div>
      <div className="grid grid-cols-2 gap-2">
        <div>
          <label className={labelCls} htmlFor="spawn-team">{t("spawn.team")}</label>
          <select id="spawn-team" value={teamId} onChange={(e) => setTeamId(e.target.value)} className={inputCls}>
            <option value="">{t("spawn.defaultTeam")}</option>
            {teams.map((team) => (
              <option key={team.id} value={team.id}>{team.name}</option>
            ))}
          </select>
        </div>
        <ModelSelect value={model} onChange={(v) => {
          setModel(v);
          const allowed = supportedEfforts(v);
          if (!allowed.includes(effort)) setEffort(allowed[0] ?? "high");
        }} models={models} supportedEfforts={supportedEfforts} />
      </div>
      <div className="grid grid-cols-2 gap-2">
        <div>
          <label className={labelCls} htmlFor="spawn-effort">{t("spawn.effort")}</label>
          <select id="spawn-effort" value={effort} onChange={(e) => setEffort(e.target.value)} className={inputCls}>
            {supportedEfforts(model).map((option) => (
              <option key={option} value={option}>{option}</option>
            ))}
          </select>
        </div>
      </div>
      <PermissionRadio value={permission} onChange={setPermission} name="spawn-permission" />
      {error ? (
        <p className="rounded bg-red-50 px-2 py-1.5 text-xs text-danger-text dark:bg-red-950/60 dark:text-danger-text" role="alert">
          {error}
        </p>
      ) : null}
      <button
        type="submit"
        disabled={busy || !prompt.trim()}
        className="w-full rounded-md bg-accent px-3 py-2 text-sm font-medium text-white hover:bg-accent/90 disabled:opacity-50"
      >
        {busy ? t("spawn.starting") : t("spawn.startAgent")}
      </button>
    </form>
  );
}

export function DelegateForm() {
  const { t } = useTranslation();
  const models = useAppStore((s) => s.models);
  const settings = useAppStore((s) => s.settings);
  const loadAll = useAppStore((s) => s.loadAll);
  const selectAgent = useAppStore((s) => s.selectAgent);
  const [goal, setGoal] = useState("");
  const [workspace, setWorkspace] = useState("");
  const [model, setModel] = useState("");
  const [effort, setEffort] = useState<string>("high");
  const [permission, setPermission] = useState<PermissionMode>(
    (settings?.default_permission_mode as PermissionMode) ?? "supervised",
  );
  const [maxWorkers, setMaxWorkers] = useState(4);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const supportedEfforts = (modelId: string): string[] => {
    const found = models.find((m) => m.modelId === modelId);
    if (!found) return EFFORTS.filter((e) => e !== "none" || modelId === "");
    if (found.variants) return found.variants;
    return EFFORTS.filter((e) => !(found.providerId === "meta" && e === "none"));
  };

  const submit = async () => {
    if (!goal.trim() || !workspace.trim()) {
      setError(t("spawn.startDelegation") + ": " + t("spawn.workspace"));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const handle = (await delegateOrchestrationUi({
        goal: goal.trim(),
        workspace: workspace.trim(),
        model: model || null,
        reasoning_effort: effort,
        permission_mode: permission,
        max_workers: maxWorkers,
      })) as { orchestrator_agent_id?: string };
      if (handle.orchestrator_agent_id) selectAgent(handle.orchestrator_agent_id);
      setGoal("");
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      className="space-y-2.5 border-t border-zinc-200 p-3 dark:border-zinc-800"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <h3 className="text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-fg-muted">
        {t("spawn.delegateTitle")}
      </h3>
      <div>
        <label className={labelCls} htmlFor="delegate-goal">{t("spawn.goal")}</label>
        <textarea
          id="delegate-goal"
          value={goal}
          onChange={(e) => setGoal(e.target.value)}
          placeholder={t("spawn.goalPlaceholder")}
          rows={3}
          className={`${inputCls} resize-y`}
        />
      </div>
      <div>
        <label className={labelCls} htmlFor="delegate-workspace">{t("spawn.workspace")}</label>
        <input
          id="delegate-workspace"
          type="text"
          value={workspace}
          onChange={(e) => setWorkspace(e.target.value)}
          placeholder={t("spawn.workspacePlaceholder")}
          className={inputCls}
        />
      </div>
      <div className="grid grid-cols-2 gap-2">
        <ModelSelect value={model} onChange={(v) => {
          setModel(v);
          const allowed = supportedEfforts(v);
          if (!allowed.includes(effort)) setEffort(allowed[0] ?? "high");
        }} models={models} supportedEfforts={supportedEfforts} />
        <div>
          <label className={labelCls} htmlFor="delegate-effort">{t("spawn.effort")}</label>
          <select id="delegate-effort" value={effort} onChange={(e) => setEffort(e.target.value)} className={inputCls}>
            {supportedEfforts(model).map((option) => (
              <option key={option} value={option}>{option}</option>
            ))}
          </select>
        </div>
      </div>
      <PermissionRadio value={permission} onChange={setPermission} name="delegate-permission" />
      <div className="grid grid-cols-2 gap-2">
        <div>
          <label className={labelCls} htmlFor="delegate-workers">{t("spawn.maxWorkers")}</label>
          <input
            id="delegate-workers"
            type="number"
            min={1}
            max={16}
            value={maxWorkers}
            onChange={(e) => setMaxWorkers(Math.max(1, Math.min(16, Number(e.target.value) || 1)))}
            className={inputCls}
          />
        </div>
      </div>
      {error ? (
        <p className="rounded bg-red-50 px-2 py-1.5 text-xs text-danger-text dark:bg-red-950/60 dark:text-danger-text" role="alert">
          {error}
        </p>
      ) : null}
      <button
        type="submit"
        disabled={busy || !goal.trim()}
        className="w-full rounded-md bg-accent px-3 py-2 text-sm font-medium text-white hover:bg-accent/90 disabled:opacity-50"
      >
        {busy ? t("spawn.starting") : t("spawn.startDelegation")}
      </button>
    </form>
  );
}
