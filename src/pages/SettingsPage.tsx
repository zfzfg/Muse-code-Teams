import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../stores/useAppStore";
import { testMusePath } from "../lib/tauri";
import type { AppSettings, PermissionMode } from "../types/api";
import { Eye, EyeOff, TriangleAlert } from "lucide-react";

const PERMISSIONS: PermissionMode[] = ["full-access", "auto", "supervised"];

const inputCls =
  "w-full rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm focus:border-accent dark:border-zinc-700 dark:bg-zinc-900";
const labelCls = "block text-sm font-semibold";
const hintCls = "mt-1 text-xs text-zinc-500 dark:text-fg-muted";

export default function SettingsPage() {
  const { t } = useTranslation();
  const settings = useAppStore((s) => s.settings);
  const saveSettings = useAppStore((s) => s.saveSettings);
  const [draft, setDraft] = useState<AppSettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [probeText, setProbeText] = useState<string | null>(null);
  const [probing, setProbing] = useState(false);
  const [showToken, setShowToken] = useState(false);

  useEffect(() => {
    if (settings) setDraft({ ...settings });
  }, [settings]);

  if (!draft) {
    return (
      <main className="flex flex-1 items-center justify-center text-sm text-zinc-500 dark:text-fg-muted">
        {t("common.loading")}
      </main>
    );
  }

  const set = <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
    setDraft((prev) => (prev ? { ...prev, [key]: value } : prev));
    setSaved(false);
  };

  const handleTest = async () => {
    setProbing(true);
    setProbeText(null);
    try {
      const probe = await testMusePath(draft.muse_path);
      setProbeText(
        probe.ok
          ? t("settings.testOk", { path: probe.resolved_path ?? "", version: probe.version ?? "" })
          : t("settings.testFailed", { error: probe.error ?? "" }),
      );
    } catch (err) {
      setProbeText(t("settings.testFailed", { error: err instanceof Error ? err.message : String(err) }));
    } finally {
      setProbing(false);
    }
  };

  const handleSave = async () => {
    setSaving(true);
    setSaveError(null);
    setSaved(false);
    try {
      const savedSettings = await saveSettings({
        ...draft,
        muse_path: draft.muse_path?.trim() ? draft.muse_path.trim() : null,
        bearer_token: draft.bearer_token?.trim() ? draft.bearer_token.trim() : null,
      });
      setDraft(savedSettings);
      setSaved(true);
    } catch (err) {
      setSaveError(t("settings.saveFailed", { error: err instanceof Error ? err.message : String(err) }));
    } finally {
      setSaving(false);
    }
  };

  return (
    <main className="nice-scroll min-h-0 flex-1 overflow-y-auto p-4">
      <div className="mx-auto max-w-3xl rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
        <h2 className="mb-4 text-lg font-bold">{t("settings.title")}</h2>

        <div className="space-y-5">
          <div>
            <label className={labelCls} htmlFor="setting-muse-path">{t("settings.musePath")}</label>
            <div className="mt-1.5 flex gap-2">
              <input
                id="setting-muse-path"
                type="text"
                value={draft.muse_path ?? ""}
                onChange={(e) => set("muse_path", e.target.value || null)}
                placeholder="muse"
                className={`${inputCls} font-mono`}
              />
              <button
                type="button"
                onClick={() => void handleTest()}
                disabled={probing}
                className="shrink-0 rounded-md border border-zinc-300 px-3 py-2 text-sm font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
              >
                {probing ? t("settings.testing") : t("settings.testPath")}
              </button>
            </div>
            <p className={hintCls}>{t("settings.musePathHint")}</p>
            {probeText ? <p className="mt-1 text-sm text-zinc-600 dark:text-zinc-300" role="status">{probeText}</p> : null}
          </div>

          <div>
            <label className={labelCls} htmlFor="setting-port">{t("settings.mcpPort")}</label>
            <input
              id="setting-port"
              type="number"
              min={1024}
              max={65535}
              value={draft.mcp_port}
              onChange={(e) => set("mcp_port", Number(e.target.value))}
              className={`${inputCls} mt-1.5`}
            />
            <p className={hintCls}>{t("settings.mcpPortHint")}</p>
          </div>

          <label className="flex items-center gap-2.5 text-sm font-medium">
            <input
              type="checkbox"
              checked={draft.mcp_enabled}
              onChange={(e) => set("mcp_enabled", e.target.checked)}
              className="h-4 w-4"
            />
            {t("settings.mcpEnabled")}
          </label>

          <div>
            <label className={labelCls} htmlFor="setting-token">{t("settings.bearerToken")}</label>
            <div className="mt-1.5 flex gap-2">
              <input
                id="setting-token"
                type={showToken ? "text" : "password"}
                value={draft.bearer_token ?? ""}
                onChange={(e) => set("bearer_token", e.target.value || null)}
                placeholder={t("settings.bearerTokenPlaceholder")}
                autoComplete="off"
                className={`${inputCls} font-mono`}
              />
              <button
                type="button"
                onClick={() => setShowToken((v) => !v)}
                className="shrink-0 rounded-md border border-zinc-300 px-3 py-2 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
                aria-pressed={showToken}
                aria-label={t("settings.toggleTokenVisibility")}
              >
                {showToken ? <EyeOff size={16} strokeWidth={1.75} aria-hidden /> : <Eye size={16} strokeWidth={1.75} aria-hidden />}
              </button>
            </div>
            <p className={hintCls}>{t("settings.bearerTokenHint")}</p>
          </div>

          <div className="grid gap-4 md:grid-cols-2">
            <div>
              <label className={labelCls} htmlFor="setting-permission">{t("settings.defaultPermission")}</label>
              <select
                id="setting-permission"
                value={draft.default_permission_mode}
                onChange={(e) => set("default_permission_mode", e.target.value as PermissionMode)}
                className={`${inputCls} mt-1.5`}
              >
                {PERMISSIONS.map((option) => (
                  <option key={option} value={option}>{t(`permission.${option}`)}</option>
                ))}
              </select>
              {draft.default_permission_mode === "full-access" ? (
                <p className="mt-1.5 flex items-start gap-1.5 text-xs font-medium text-danger-text" role="alert">
                  <TriangleAlert size={14} strokeWidth={1.75} className="mt-0.5 shrink-0" aria-hidden />
                  {t("permission.fullDesc")}
                </p>
              ) : null}
            </div>
            <div>
              <label className={labelCls} htmlFor="setting-max-agents">{t("settings.maxAgents")}</label>
              <input
                id="setting-max-agents"
                type="number"
                min={1}
                max={64}
                value={draft.max_concurrent_agents}
                onChange={(e) => set("max_concurrent_agents", Number(e.target.value))}
                className={`${inputCls} mt-1.5`}
              />
            </div>
            <div>
              <label className={labelCls} htmlFor="setting-language">{t("settings.language")}</label>
              <select
                id="setting-language"
                value={draft.language}
                onChange={(e) => set("language", e.target.value)}
                className={`${inputCls} mt-1.5`}
              >
                <option value="de">Deutsch</option>
                <option value="en">English</option>
              </select>
            </div>
            <div>
              <label className={labelCls} htmlFor="setting-theme">{t("settings.theme")}</label>
              <select
                id="setting-theme"
                value={draft.theme}
                onChange={(e) => set("theme", e.target.value)}
                className={`${inputCls} mt-1.5`}
              >
                <option value="system">{t("header.themeSystem")}</option>
                <option value="dark">{t("header.themeDark")}</option>
                <option value="light">{t("header.themeLight")}</option>
              </select>
            </div>
          </div>

          <div className="space-y-2">
            <label className="flex items-center gap-2.5 text-sm font-medium">
              <input
                type="checkbox"
                checked={draft.autostart}
                onChange={(e) => set("autostart", e.target.checked)}
                className="h-4 w-4"
              />
              {t("settings.autostart")}
            </label>
            <label className="flex items-center gap-2.5 text-sm font-medium">
              <input
                type="checkbox"
                checked={draft.minimize_to_tray}
                onChange={(e) => set("minimize_to_tray", e.target.checked)}
                className="h-4 w-4"
              />
              {t("settings.minimizeToTray")}
            </label>
          </div>

          {saveError ? (
            <p className="rounded bg-red-50 px-3 py-2 text-sm text-danger-text dark:bg-red-950/60 dark:text-danger-text" role="alert">
              {saveError}
            </p>
          ) : null}
          {saved ? (
            <p className="rounded bg-emerald-50 px-3 py-2 text-sm text-live dark:bg-emerald-950/60 dark:text-live" role="status">
              {t("settings.saved")}
            </p>
          ) : null}

          <button
            type="button"
            onClick={() => void handleSave()}
            disabled={saving}
            className="rounded-md bg-accent px-5 py-2.5 text-sm font-medium text-white hover:bg-accent/90 disabled:opacity-50"
          >
            {saving ? t("settings.saving") : t("settings.save")}
          </button>
        </div>
      </div>
    </main>
  );
}
