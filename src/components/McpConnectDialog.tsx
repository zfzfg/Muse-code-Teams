import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../stores/useAppStore";
import { getMcpConnectInfo } from "../lib/tauri";
import type { McpConnectInfo } from "../types/api";
import Dialog from "./ui/Dialog";

export default function McpConnectDialog() {
  const { t } = useTranslation();
  const open = useAppStore((s) => s.connectOpen);
  const setOpen = useAppStore((s) => s.setConnectOpen);
  const [info, setInfo] = useState<McpConnectInfo | null>(null);
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  const loadInfo = useCallback(async () => {
    try {
      const data = await getMcpConnectInfo();
      setLoadError(null);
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
    void Promise.resolve().then(() => loadInfo());
  }, [open, loadInfo]);

  const handleClose = () => {
    setCopied(false);
    setCopyError(null);
    setOpen(false);
  };

  const copiedTimerRef = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(copiedTimerRef.current), []);

  const copyCommand = async () => {
    if (!info) return;
    try {
      await navigator.clipboard.writeText(info.claude_command);
      setCopied(true);
      setCopyError(null);
      window.clearTimeout(copiedTimerRef.current);
      copiedTimerRef.current = window.setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopyError(t("dialog.copyFailed"));
    }
  };

  return (
    <Dialog open={open} onClose={handleClose} title={t("dialog.title")}>
      <p className="text-sm text-zinc-600 dark:text-zinc-300">{t("dialog.description")}</p>
      <ol className="mt-2 list-none space-y-1 text-sm text-zinc-600 dark:text-zinc-300">
        <li>{t("dialog.step1")}</li>
        <li>{t("dialog.step2")}</li>
      </ol>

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
            onClick={handleClose}
            className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-white"
          >
            {t("dialog.close")}
          </button>
        </div>
    </Dialog>
  );
}
