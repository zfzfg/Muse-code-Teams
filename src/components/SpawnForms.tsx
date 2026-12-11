import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast, useAppStore } from "../stores/useAppStore";
import { delegateOrchestrationUi, pickWorkspaceFolder, spawnAgentUi } from "../lib/tauri";
import type { PermissionMode } from "../types/api";
import { RefreshCw, TriangleAlert } from "lucide-react";

const EFFORTS = ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"] as const;
const PERMISSIONS: PermissionMode[] = ["supervised", "auto", "full-access"];
const PERMISSION_DESC: Record<PermissionMode, string> = {
  supervised: "permission.supervisedDesc",
  auto: "permission.autoDesc",
  "full-access": "permission.fullDesc",
};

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
      <legend className="text-sm font-medium">{t("spawn.permission")}</legend>
      <div className="mt-1.5 space-y-1.5">
        {PERMISSIONS.map((option) => {
          const isFull = option === "full-access";
          return (
            // Wraps the radio and links via htmlFor; the dynamic text
            // expression is not statically visible to jsx-a11y.
            // eslint-disable-next-line jsx-a11y/label-has-associated-control
            <label
              key={option}
              htmlFor={`${name}-${option}`}
              className={`flex cursor-pointer items-start gap-2 rounded-md border px-2.5 py-1.5 text-sm ${
                value === option
                  ? "border-accent bg-accent/10"
                  : "border-zinc-300 hover:bg-zinc-50 dark:border-zinc-700 dark:hover:bg-zinc-800/60"
              }`}
            >
              <input
                id={`${name}-${option}`}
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
                <span className="block text-xs text-fg-muted">{t(PERMISSION_DESC[option])}</span>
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
const labelCls = "mb-1 block text-sm font-medium";

const RECENT_WORKSPACES_KEY = "mct-recent-workspaces";

function loadRecentWorkspaces(): string[] {
  try {
    const raw = window.localStorage.getItem(RECENT_WORKSPACES_KEY);
    const parsed = raw ? (JSON.parse(raw) as unknown) : [];
    return Array.isArray(parsed) ? parsed.filter((s): s is string => typeof s === "string").slice(0, 5) : [];
  } catch {
    return [];
  }
}

function saveRecentWorkspace(path: string) {
  try {
    const next = [path, ...loadRecentWorkspaces().filter((p) => p !== path)].slice(0, 5);
    window.localStorage.setItem(RECENT_WORKSPACES_KEY, JSON.stringify(next));
  } catch {
    // storage unavailable
  }
}

function FieldError({ id, message }: { id: string; message: string | null }) {
  if (!message) return null;
  return (
    <p id={id} className="mt-1 text-xs font-medium text-danger-text" role="alert">
      {message}
    </p>
  );
}

function WorkspaceField({
  id,
  value,
  onChange,
  error,
}: {
  id: string;
  value: string;
  onChange: (value: string) => void;
  error: string | null;
}) {
  const { t } = useTranslation();
  const [recent] = useState<string[]>(() => loadRecentWorkspaces());
  const listId = `${id}-recent`;
  const errorId = `${id}-error`;
  return (
    <div>
      <label className={labelCls} htmlFor={id}>
        {t("spawn.workspace")}
      </label>
      <div className="flex gap-1.5">
        <input
          id={id}
          type="text"
          value={value}
          list={listId}
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? errorId : undefined}
          onChange={(e) => onChange(e.target.value)}
          placeholder={t("spawn.workspacePlaceholder")}
          className={inputCls}
        />
        <datalist id={listId} aria-label={t("spawn.recentWorkspaces")}>
          {recent.map((path) => (
            <option key={path} value={path} />
          ))}
        </datalist>
        <button
          type="button"
          onClick={() => {
            void pickWorkspaceFolder()
              .then((picked) => {
                if (picked) onChange(picked);
              })
              .catch((err) =>
                toast.error(
                  t("errors.actionFailed", {
                    action: t("spawn.workspace"),
                    message: err instanceof Error ? err.message : String(err),
                  }),
                ),
              );
          }}
          className="shrink-0 rounded-md border border-zinc-300 px-2.5 text-sm font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
        >
          {t("spawn.browse")}
        </button>
      </div>
      <FieldError id={errorId} message={error} />
    </div>
  );
}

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
          <RefreshCw size={14} strokeWidth={1.75} aria-hidden />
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
  const [promptError, setPromptError] = useState<string | null>(null);
  const [workspaceError, setWorkspaceError] = useState<string | null>(null);

  const supportedEfforts = (modelId: string): string[] => {
    const found = models.find((m) => m.modelId === modelId);
    if (!found) return [...EFFORTS];
    if (found.variants) return found.variants;
    return EFFORTS.filter((e) => !(found.providerId === "meta" && e === "none"));
  };

  const submit = async () => {
    const ws = workspace.trim() || teams.find((team) => team.id === teamId)?.workspace || "";
    let valid = true;
    if (!prompt.trim()) {
      setPromptError(t("spawn.errors.promptRequired"));
      valid = false;
    }
    if (!ws) {
      setWorkspaceError(t("spawn.errors.workspaceRequired"));
      valid = false;
    }
    if (!valid) return;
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
      saveRecentWorkspace(ws);
      setPrompt("");
      await loadAll();
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      if (message.includes("workspace does not exist")) {
        setWorkspaceError(t("spawn.errors.workspaceNotFound"));
      } else {
        setError(message);
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      className="space-y-4"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <div>
        <label className={labelCls} htmlFor="spawn-prompt">{t("spawn.prompt")}</label>
        <textarea
          id="spawn-prompt"
          value={prompt}
          aria-invalid={promptError ? true : undefined}
          aria-describedby={promptError ? "spawn-prompt-error" : undefined}
          onChange={(e) => {
            setPrompt(e.target.value);
            if (e.target.value.trim()) setPromptError(null);
          }}
          placeholder={t("spawn.promptPlaceholder")}
          rows={3}
          className={`${inputCls} resize-y`}
        />
        <FieldError id="spawn-prompt-error" message={promptError} />
      </div>
      <WorkspaceField
        id="spawn-workspace"
        value={workspace}
        error={workspaceError}
        onChange={(value) => {
          setWorkspace(value);
          if (value.trim()) setWorkspaceError(null);
        }}
      />
      <PermissionRadio value={permission} onChange={setPermission} name="spawn-permission" />
      <details>
        <summary className="cursor-pointer text-sm font-medium text-fg-muted">{t("spawn.advanced")}</summary>
        <div className="mt-2.5 space-y-2.5">
          <div>
            <label className={labelCls} htmlFor="spawn-team">{t("spawn.team")}</label>
            <select id="spawn-team" value={teamId} onChange={(e) => setTeamId(e.target.value)} className={inputCls}>
              <option value="">{t("spawn.defaultTeam")}</option>
              {teams.map((team) => (
                <option key={team.id} value={team.id}>{team.name}</option>
              ))}
            </select>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <ModelSelect value={model} onChange={(v) => {
              setModel(v);
              const allowed = supportedEfforts(v);
              if (!allowed.includes(effort)) setEffort(allowed[0] ?? "high");
            }} models={models} supportedEfforts={supportedEfforts} />
            <div>
              <label className={labelCls} htmlFor="spawn-effort">{t("spawn.effort")}</label>
              <select id="spawn-effort" value={effort} onChange={(e) => setEffort(e.target.value)} className={inputCls}>
                {supportedEfforts(model).map((option) => (
                  <option key={option} value={option}>{option}</option>
                ))}
              </select>
            </div>
          </div>
        </div>
      </details>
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
  const [goalError, setGoalError] = useState<string | null>(null);
  const [workspaceError, setWorkspaceError] = useState<string | null>(null);

  const supportedEfforts = (modelId: string): string[] => {
    const found = models.find((m) => m.modelId === modelId);
    if (!found) return EFFORTS.filter((e) => e !== "none" || modelId === "");
    if (found.variants) return found.variants;
    return EFFORTS.filter((e) => !(found.providerId === "meta" && e === "none"));
  };

  const submit = async () => {
    let valid = true;
    if (!goal.trim()) {
      setGoalError(t("spawn.errors.goalRequired"));
      valid = false;
    }
    if (!workspace.trim()) {
      setWorkspaceError(t("spawn.errors.workspaceRequired"));
      valid = false;
    }
    if (!valid) return;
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
      saveRecentWorkspace(workspace.trim());
      setGoal("");
      await loadAll();
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      if (message.includes("workspace does not exist")) {
        setWorkspaceError(t("spawn.errors.workspaceNotFound"));
      } else {
        setError(message);
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      className="space-y-4"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <div>
        <label className={labelCls} htmlFor="delegate-goal">{t("spawn.goal")}</label>
        <textarea
          id="delegate-goal"
          value={goal}
          aria-invalid={goalError ? true : undefined}
          aria-describedby={goalError ? "delegate-goal-error" : undefined}
          onChange={(e) => {
            setGoal(e.target.value);
            if (e.target.value.trim()) setGoalError(null);
          }}
          placeholder={t("spawn.goalPlaceholder")}
          rows={3}
          className={`${inputCls} resize-y`}
        />
        <FieldError id="delegate-goal-error" message={goalError} />
      </div>
      <WorkspaceField
        id="delegate-workspace"
        value={workspace}
        error={workspaceError}
        onChange={(value) => {
          setWorkspace(value);
          if (value.trim()) setWorkspaceError(null);
        }}
      />
      <PermissionRadio value={permission} onChange={setPermission} name="delegate-permission" />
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
      <details>
        <summary className="cursor-pointer text-sm font-medium text-fg-muted">{t("spawn.advanced")}</summary>
        <div className="mt-2.5 grid grid-cols-2 gap-2">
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
      </details>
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
