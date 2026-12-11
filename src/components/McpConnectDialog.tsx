import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../stores/useAppStore";
import { getMcpConnectInfo } from "../lib/tauri";
import type { McpConnectInfo } from "../types/api";

export default function McpConnectDialog() {
  const { t } = useTranslation();
  const open = useAppStore((s) => s.connectOpen);
  const setOpen = useAppStore((s) => s.setConnectOpen);
  const [info, setInfo] = useState<McpConnectInfo | null>(null);
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const loadInfo = useCallback(async () => {
    setLoadError(null);
    try {
      const data = await getMcpConnectInfo();
      setInfo(data);
    } catch (err) {
      setInfo(null);
      setLoadError(
        t("errors.actionFailed", {
          action: t("errors.connectInfo"),
          message: err instanceof Error ? err.message : String(err),
        }),
      );
    }
  }, [t]);

  useEffect(() => {
    if (!open) return;
    setCopied(false);
    setCopyError(null);
    void loadInfo();
  }, [open, loadInfo]);

  if (!open) return null;

  const copyCommand = async () => {
    if (!info) return;
    try {
      await navigator.clipboard.writeText(info.claude_command);
      setCopied(true);
      setCopyError(null);
    } catch {
      setCopyError(t("dialog.copyFailed"));
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4" role="dialog" aria-modal="true" aria-label={t("dialog.title")}>
      <button
        type="button"
        aria-label={t("common.close")}
        className="absolute inset-0 cursor-default bg-black/50"
        onClick={() => setOpen(false)}
      />
      <div className="relative w-full max-w-2xl rounded-xl border border-zinc-200 bg-white p-5 shadow-2xl dark:border-zinc-700 dark:bg-zinc-900">
        <div className="mb-2 flex items-start justify-between gap-4">
          <h2 className="text-lg font-bold">{t("dialog.title")}</h2>
          <button
            type="button"
            onClick={() => setOpen(false)}
            className="rounded-md px-2 py-1 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
            aria-label={t("common.close")}
          >
            ✕
          </button>
        </div>
        <p className="text-sm text-zinc-600 dark:text-zinc-300">{t("dialog.description")}</p>

        {info ? (
          <>
            <div className="mt-4">
              <div className="mb-1 text-xs font-semibold uppercase tracking-wide text-fg-muted">
                {t("dialog.endpoint")}
              </div>
              <code className="block break-all rounded-md bg-zinc-100 px-3 py-2 font-mono text-sm dark:bg-zinc-800">
                {info.url}
              </code>
            </div>

            <div className="mt-4 flex items-start gap-2">
              <code className="nice-scroll min-w-0 flex-1 overflow-x-auto whitespace-nowrap rounded-md bg-zinc-900 px-3 py-2.5 font-mono text-[13px] text-live dark:bg-black">
                {info.claude_command}
              </code>
              <button
                type="button"
                onClick={() => void copyCommand()}
                className="shrink-0 rounded-md bg-accent px-3 py-2.5 text-sm font-medium text-white hover:bg-accent/90"
              >
                {copied ? t("dialog.copied") : t("dialog.copy")}
              </button>
            </div>
            {copyError ? (
              <p className="mt-1.5 text-sm text-danger-text dark:text-danger-text" role="alert">{copyError}</p>
            ) : null}
            {info.token_required ? (
              <p className="mt-2 text-xs text-amber-600 dark:text-amber-400">{t("dialog.tokenHint")}</p>
            ) : null}

            <div className="mt-4">
              <div className="mb-1 text-xs font-semibold uppercase tracking-wide text-fg-muted">
                {t("dialog.removeTitle")}
              </div>
              <code className="block overflow-x-auto whitespace-nowrap rounded-md bg-zinc-100 px-3 py-2 font-mono text-[13px] dark:bg-zinc-800">
                {info.remove_command}
              </code>
            </div>
          </>
        ) : loadError ? (
          <div className="mt-4" role="alert">
            <p className="rounded bg-red-50 px-3 py-2 text-sm text-danger-text dark:bg-red-950/60 dark:text-danger-text">
              {loadError}
            </p>
            <button
              type="button"
              onClick={() => void loadInfo()}
              className="mt-3 rounded-md bg-accent px-3 py-1.5 text-sm font-medium text-white hover:bg-accent/90"
            >
              {t("errors.retry")}
            </button>
          </div>
        ) : (
          <p className="mt-4 text-sm text-zinc-500 dark:text-fg-muted">{t("common.loading")}</p>
        )}

        <div className="mt-5 flex justify-end">
          <button
            type="button"
            onClick={() => setOpen(false)}
            className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-white"
          >
            {t("dialog.close")}
          </button>
        </div>
      </div>
    </div>
  );
}
