import { useEffect, useId, useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";

interface DialogProps {
  open: boolean;
  onClose: () => void;
  /** Visible title rendered as the dialog heading (aria-labelledby). */
  title: ReactNode;
  children: ReactNode;
  /** "dialog" = centred modal, "sheet" = right-hand drawer. */
  variant?: "dialog" | "sheet";
  /** Extra classes for the inner panel (e.g. max width for sheets). */
  panelClassName?: string;
}

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * Native <dialog> based modal: showModal() provides the focus trap,
 * Escape handling (cancel event) and inert background. Focus moves
 * to the first interactive element in the content and returns to
 * the element that opened the dialog when it closes.
 */
export default function Dialog({
  open,
  onClose,
  title,
  children,
  variant = "dialog",
  panelClassName = "",
}: DialogProps) {
  const { t } = useTranslation();
  const dialogRef = useRef<HTMLDialogElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const returnFocusRef = useRef<Element | null>(null);
  const wasOpenRef = useRef(false);
  const closeTimerRef = useRef<number | undefined>(undefined);
  const titleId = useId();

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      window.clearTimeout(closeTimerRef.current);
      dialog.classList.remove("mct-closing");
      returnFocusRef.current = document.activeElement;
      try {
        dialog.showModal();
      } catch {
        dialog.setAttribute("open", "");
      }
      const first = contentRef.current?.querySelector<HTMLElement>(FOCUSABLE);
      (first ?? dialog).focus();
    } else if (open && dialog.open) {
      window.clearTimeout(closeTimerRef.current);
      dialog.classList.remove("mct-closing");
    } else if (!open && dialog.open) {
      // Exit animation runs before the native close (150 ms dialog,
      // 180 ms sheet — see index.css keyframes).
      dialog.classList.add("mct-closing");
      closeTimerRef.current = window.setTimeout(() => {
        if (dialog.open) dialog.close();
        dialog.classList.remove("mct-closing");
      }, 160);
    }
    if (!open && wasOpenRef.current) {
      const target = returnFocusRef.current;
      if (target instanceof HTMLElement && target.isConnected) {
        target.focus();
      }
      returnFocusRef.current = null;
    }
    wasOpenRef.current = open;
  }, [open]);

  useEffect(
    () => () => {
      window.clearTimeout(closeTimerRef.current);
    },
    [],
  );

  const handleCancel = (e: React.SyntheticEvent) => {
    e.preventDefault();
    onClose();
  };

  const handleBackdropClick = (e: React.MouseEvent) => {
    if (e.target === dialogRef.current) onClose();
  };

  const isSheet = variant === "sheet";

  return (
    // Native <dialog> is modal/focusable by itself; the handlers below
    // implement Escape/backdrop semantics the element cannot do alone.
    // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      onCancel={handleCancel}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          onClose();
        }
      }}
      onClick={handleBackdropClick}
      className={
        isSheet
          ? "mct-dialog m-0 ml-auto h-[100dvh] max-h-[100dvh] w-full max-w-md border-0 bg-transparent p-0 shadow-none backdrop:bg-black/40"
          : "mct-dialog m-auto w-[calc(100vw-2rem)] max-w-2xl border-0 bg-transparent p-0 shadow-none backdrop:bg-black/50"
      }
    >
      <div
        className={
          (isSheet
            ? "mct-sheet-panel nice-scroll flex h-full flex-col overflow-y-auto border-l border-border bg-panel shadow-2xl "
            : "mct-dialog-panel nice-scroll max-h-[calc(100dvh-2rem)] overflow-y-auto rounded-xl border border-border bg-panel p-5 shadow-2xl ") +
          panelClassName
        }
      >
        <div className="mb-3 flex items-start justify-between gap-4">
          <h2 id={titleId} className="text-lg font-bold">
            {title}
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md px-2 py-1 text-fg-muted hover:bg-zinc-100 dark:hover:bg-zinc-800"
            aria-label={t("common.close")}
          >
            <X size={16} strokeWidth={1.75} aria-hidden />
          </button>
        </div>
        <div ref={contentRef}>{children}</div>
      </div>
    </dialog>
  );
}

export function Sheet(props: DialogProps) {
  return <Dialog {...props} variant="sheet" />;
}
