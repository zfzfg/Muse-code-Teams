import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { useAppStore, type ToastItem } from "../stores/useAppStore";

function ToastCard({ toast }: { toast: ToastItem }) {
  const { t } = useTranslation();
  const dismissToast = useAppStore((s) => s.dismissToast);
  const [paused, setPaused] = useState(false);
  const [remaining, setRemaining] = useState(5000);

  useEffect(() => {
    if (toast.kind === "error") return;
    const timer = window.setInterval(() => {
      if (paused || document.visibilityState !== "visible") return;
      setRemaining((ms) => {
        if (ms <= 250) {
          dismissToast(toast.id);
          return 0;
        }
        return ms - 250;
      });
    }, 250);
    return () => window.clearInterval(timer);
  }, [toast.id, toast.kind, paused, dismissToast]);

  return (
    <div
      className={`toast-item pointer-events-auto flex items-start gap-2 rounded-lg border px-3 py-2 shadow-lg ${
        toast.kind === "error"
          ? "border-red-300 bg-red-50 text-red-900 dark:border-red-900 dark:bg-red-950 dark:text-red-100"
          : toast.kind === "success"
            ? "border-emerald-300 bg-emerald-50 text-emerald-900 dark:border-emerald-900 dark:bg-emerald-950 dark:text-emerald-100"
            : "border-zinc-300 bg-white text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
      }`}
      role={toast.kind === "error" ? "alert" : "status"}
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
    >
      <p className="min-w-0 flex-1 text-sm">{toast.message}</p>
      {toast.actionLabel ? (
        <button
          type="button"
          className="shrink-0 font-semibold underline"
          onClick={() => {
            toast.onAction?.();
            dismissToast(toast.id);
          }}
        >
          {toast.actionLabel}
        </button>
      ) : null}
      <button
        type="button"
        aria-label={t("errors.dismiss")}
        className="shrink-0 rounded px-1"
        onClick={() => dismissToast(toast.id)}
      >
        <X size={14} strokeWidth={1.75} aria-hidden />
      </button>
    </div>
  );
}

export default function Toaster() {
  const toasts = useAppStore((s) => s.toasts);
  if (toasts.length === 0) return null;
  return (
    <div className="pointer-events-none fixed bottom-4 right-4 z-[70] flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2" aria-live="polite">
      {toasts.map((toast) => (
        <ToastCard key={toast.id} toast={toast} />
      ))}
    </div>
  );
}
