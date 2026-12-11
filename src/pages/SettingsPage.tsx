import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { toast, useAppStore } from "../stores/useAppStore";
import { testMusePath } from "../lib/tauri";
import type { AppSettings, PermissionMode } from "../types/api";
import { Copy, Eye, EyeOff, RefreshCw, TriangleAlert } from "lucide-react";

const inputCls =
  "w-full rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm focus:border-accent dark:border-zinc-700 dark:bg-zinc-900";
const labelCls = "block text-sm font-semibold";
const hintCls = "mt-1 text-xs text-zinc-500 dark:text-zinc-400";

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h3 className="mb-3 text-base font-semibold">{title}</h3>
      <div className="space-y-4">{children}</div>
    </section>
  );
}

function generateToken(): string {
  const bytes = new Uint8Array(32);
  window.crypto.getRandomValues(bytes);
  let binary = "";
  bytes.forEach((b) => {
    binary += String.fromCharCode(b);
  });
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function normalize(s: AppSettings): AppSettings {
  const token = s.bearer_token?.trim() ? s.bearer_token.trim() : null;
  return {
    ...s,
    muse_path: s.muse_path?.trim() ? s.muse_path.trim() : null,
    bearer_token: token,
    token_disabled: token ? false : true,
  };
}

export default function SettingsPage() {
  const { t } = useTranslation();
  const settings = useAppStore((s) => s.settings);
  const saveSettings = useAppStore((s) => s.saveSettings);
  const setConnectOpen = useAppStore((s) => s.setConnectOpen);
  const setSettingsDirty = useAppStore((s) => s.setSettingsDirty);
  const [draft, setDraft] = useState<AppSettings | null>(null);
  const [basis, setBasis] = useState<AppSettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [probeText, setProbeText] = useState<string | null>(null);
  const [probing, setProbing] = useState(false);
  const [showToken, setShowToken] = useState(false);
  const [tokenRegenerated, setTokenRegenerated] = useState(false);
  const [portText, setPortText] = useState("47821");
  const [maxText, setMaxText] = useState("8");
  const [portError, setPortError] = useState<string | null>(null);
  const [maxError, setMaxError] = useState<string | null>(null);

  // Sync draft when the stored settings object changes (React's
  // "adjust state during render" pattern for derived state).
  const [prevSettings, setPrevSettings] = useState<AppSettings | null>(null);
  if (settings && settings !== prevSettings) {
    setPrevSettings(settings);
    setDraft({ ...settings });
    if (!basis) {
      setBasis({ ...settings });
      setPortText(String(settings.mcp_port));
      setMaxText(String(settings.max_concurrent_agents));
    }
  }

  const dirty =
    draft !== null &&
    basis !== null &&
    JSON.stringify(normalize(draft)) !== JSON.stringify(normalize(basis));

  useEffect(() => {
    setSettingsDirty(dirty);
  }, [dirty, setSettingsDirty]);

  useEffect(
    () => () => {
      setSettingsDirty(false);
    },
    [setSettingsDirty],
  );

  useEffect(() => {
    if (!dirty) return;
    const handler = (e: BeforeUnloadEvent) => {
      e.preventDefault();
    };
    window.addEventListener("beforeunload", handler);
    return () => window.removeEventListener("beforeunload", handler);
  }, [dirty]);

  if (!draft) {
    return (
      <main className="flex flex-1 items-center justify-center text-sm text-zinc-500 dark:text-zinc-400">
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
    if (portError || maxError) return;
    setSaving(true);
    setSaveError(null);
    setSaved(false);
    try {
      const savedSettings = await saveSettings(normalize(draft));
      setDraft(savedSettings);
      setBasis(savedSettings);
      setPortText(String(savedSettings.mcp_port));
      setMaxText(String(savedSettings.max_concurrent_agents));
      setSaved(true);
    } catch (err) {
      setSaveError(t("settings.saveFailed", { error: err instanceof Error ? err.message : String(err) }));
    } finally {
      setSaving(false);
    }
  };

  const handleDiscard = () => {
    if (!basis) return;
    setDraft({ ...basis });
    setPortText(String(basis.mcp_port));
    setMaxText(String(basis.max_concurrent_agents));
    setPortError(null);
    setMaxError(null);
    setSaveError(null);
    setTokenRegenerated(false);
  };

  const onPortChange = (value: string) => {
    setPortText(value);
    const n = Number(value);
    if (Number.isInteger(n) && n >= 1024 && n <= 65535) {
      set("mcp_port", n);
      setPortError(null);
    } else {
      setPortError(t("settings.errors.portInvalid"));
    }
  };

  const onMaxChange = (value: string) => {
    setMaxText(value);
    const n = Number(value);
    if (Number.isInteger(n) && n >= 1 && n <= 64) {
      set("max_concurrent_agents", n);
      setMaxError(null);
    } else {
      setMaxError(t("settings.errors.maxAgentsInvalid"));
    }
  };

  const copyToken = async () => {
    const token = draft.bearer_token?.trim();
    if (!token) return;
    try {
      await navigator.clipboard.writeText(token);
      toast.success(t("dialog.copied"));
    } catch {
      toast.error(t("dialog.copyFailed"));
    }
  };

  const portChanged = basis !== null && draft.mcp_port !== basis.mcp_port;

  return (
    <main className="nice-scroll min-h-0 flex-1 overflow-y-auto p-4">
      <div className="mx-auto max-w-3xl rounded-lg border border-border bg-panel p-5">
        <h2 className="mb-5 text-lg font-bold">{t("settings.title")}</h2>

        <div className="space-y-7">
          <Section title={t("settings.sectionCli")}>
            <div>
              <label className={labelCls} htmlFor="setting-muse-path">
                {t("settings.musePath")}
              </label>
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
              {probeText ? (
                <p className="mt-1 text-sm text-zinc-600 dark:text-zinc-300" role="status">
                  {probeText}
                </p>
              ) : null}
            </div>
          </Section>

          <Section title={t("settings.sectionMcp")}>
            <div>
              <label className={labelCls} htmlFor="setting-port">
                {t("settings.mcpPort")}
              </label>
              <input
                id="setting-port"
                type="text"
                inputMode="numeric"
                value={portText}
                aria-invalid={portError ? true : undefined}
                aria-describedby={portError ? "setting-port-error" : "setting-port-hint"}
                onChange={(e) => onPortChange(e.target.value)}
                className={`${inputCls} mt-1.5`}
              />
              <p id="setting-port-hint" className={hintCls}>
                {t("settings.mcpPortHint")}
              </p>
              {portError ? (
                <p id="setting-port-error" className="mt-1 text-xs font-medium text-danger-text" role="alert">
                  {portError}
                </p>
              ) : null}
              {portChanged ? (
                <p className="mt-1.5 flex flex-wrap items-center gap-2 text-xs text-amber-700 dark:text-amber-300">
                  <span>{t("settings.portReconnectHint")}</span>
                  <button
                    type="button"
                    onClick={() => setConnectOpen(true)}
                    className="font-semibold text-accent-text underline"
                  >
                    {t("header.connectClaude")}
                  </button>
                </p>
              ) : null}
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
              <label className={labelCls} htmlFor="setting-token">
                {t("settings.bearerToken")}
              </label>
              <div className="mt-1.5 flex gap-2">
                <input
                  id="setting-token"
                  type={showToken ? "text" : "password"}
                  value={draft.bearer_token ?? ""}
                  onChange={(e) => {
                    set("bearer_token", e.target.value || null);
                    setTokenRegenerated(false);
                  }}
                  placeholder={t("settings.bearerTokenPlaceholder")}
                  autoComplete="off"
                  className={`${inputCls} font-mono`}
                />
                <button
                  type="button"
                  onClick={() => setShowToken((v) => !v)}
                  className="shrink-0 rounded-md border border-zinc-300 px-2.5 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
                  aria-pressed={showToken}
                  aria-label={t("settings.toggleTokenVisibility")}
                >
                  {showToken ? (
                    <EyeOff size={16} strokeWidth={1.75} aria-hidden />
                  ) : (
                    <Eye size={16} strokeWidth={1.75} aria-hidden />
                  )}
                </button>
                <button
                  type="button"
                  onClick={() => void copyToken()}
                  disabled={!draft.bearer_token?.trim()}
                  aria-label={t("settings.copyToken")}
                  title={t("settings.copyToken")}
                  className="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-zinc-300 px-2.5 text-sm hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:hover:bg-zinc-800"
                >
                  <Copy size={14} strokeWidth={1.75} aria-hidden />
                  <span className="max-[1199px]:hidden">{t("settings.copyToken")}</span>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    set("bearer_token", generateToken());
                    setTokenRegenerated(true);
                  }}
                  className="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-zinc-300 px-2.5 text-sm font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
                >
                  <RefreshCw size={14} strokeWidth={1.75} aria-hidden />
                  <span className="max-[1199px]:hidden">{t("settings.regenerateToken")}</span>
                </button>
              </div>
              <p className={hintCls}>{t("settings.bearerTokenHint")}</p>
              {!draft.bearer_token?.trim() ? (
                <p
                  className="mt-1.5 flex items-start gap-1.5 text-xs font-medium text-amber-700 dark:text-amber-300"
                  role="alert"
                >
                  <TriangleAlert size={14} strokeWidth={1.75} className="mt-0.5 shrink-0" aria-hidden />
                  {t("settings.tokenDisabledWarning")}
                </p>
              ) : null}
              {tokenRegenerated ? (
                <p className="mt-1.5 text-xs text-fg-muted" role="status">
                  {t("settings.tokenRegenerated")}
                </p>
              ) : null}
            </div>
          </Section>

          <Section title={t("settings.sectionAgents")}>
            <div>
              <label className={labelCls} htmlFor="setting-permission">
                {t("settings.defaultPermission")}
              </label>
              <select
                id="setting-permission"
                value={draft.default_permission_mode}
                onChange={(e) => set("default_permission_mode", e.target.value as PermissionMode)}
                className={`${inputCls} mt-1.5`}
              >
                {(["supervised", "auto", "full-access"] as PermissionMode[]).map((option) => (
                  <option key={option} value={option}>
                    {t(`permission.${option}`)}
                  </option>
                ))}
              </select>
              {draft.default_permission_mode === "full-access" ? (
                <p
                  className="mt-1.5 flex items-start gap-1.5 text-xs font-medium text-danger-text"
                  role="alert"
                >
                  <TriangleAlert size={14} strokeWidth={1.75} className="mt-0.5 shrink-0" aria-hidden />
                  {t("permission.fullDesc")}
                </p>
              ) : null}
            </div>
            <div>
              <label className={labelCls} htmlFor="setting-max-agents">
                {t("settings.maxAgents")}
              </label>
              <input
                id="setting-max-agents"
                type="text"
                inputMode="numeric"
                value={maxText}
                aria-invalid={maxError ? true : undefined}
                aria-describedby={maxError ? "setting-max-error" : undefined}
                onChange={(e) => onMaxChange(e.target.value)}
                className={`${inputCls} mt-1.5`}
              />
              {maxError ? (
                <p id="setting-max-error" className="mt-1 text-xs font-medium text-danger-text" role="alert">
                  {maxError}
                </p>
              ) : null}
            </div>
          </Section>

          <Section title={t("settings.sectionAppearance")}>
            <div className="grid gap-4 md:grid-cols-2">
              <div>
                <label className={labelCls} htmlFor="setting-language">
                  {t("settings.language")}
                </label>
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
                <label className={labelCls} htmlFor="setting-theme">
                  {t("settings.theme")}
                </label>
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
          </Section>

          <Section title={t("settings.sectionSystem")}>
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
          </Section>

          {saveError ? (
            <p
              className="rounded bg-red-50 px-3 py-2 text-sm text-danger-text dark:bg-red-950/60 dark:text-danger-text"
              role="alert"
            >
              {saveError}
            </p>
          ) : null}
          {saved && !dirty ? (
            <p
              className="rounded bg-emerald-50 px-3 py-2 text-sm text-live dark:bg-emerald-950/60 dark:text-live"
              role="status"
            >
              {t("settings.saved")}
            </p>
          ) : null}

          {dirty ? (
            <div className="sticky bottom-4 flex flex-wrap items-center gap-3 rounded-lg border border-zinc-700 bg-zinc-900 px-4 py-3 text-white shadow-xl dark:border-zinc-700 dark:bg-zinc-800">
              <span className="flex-1 text-sm font-medium">{t("settings.unsavedChanges")}</span>
              <button
                type="button"
                onClick={handleDiscard}
                className="rounded-md border border-zinc-500 px-3 py-1.5 text-sm font-medium hover:bg-zinc-800 dark:hover:bg-zinc-700"
              >
                {t("settings.discard")}
              </button>
              <button
                type="button"
                onClick={() => void handleSave()}
                disabled={saving || !!portError || !!maxError}
                className="rounded-md bg-accent px-4 py-1.5 text-sm font-medium text-white hover:bg-accent/90 disabled:opacity-50"
              >
                {saving ? t("settings.saving") : t("settings.save")}
              </button>
            </div>
          ) : null}
        </div>
      </div>
    </main>
  );
}
