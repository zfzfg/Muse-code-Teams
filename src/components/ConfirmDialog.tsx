import { useTranslation } from "react-i18next";
import Dialog from "./ui/Dialog";

interface ConfirmDialogProps {
  open: boolean;
  title: string;
  message: string;
  confirmLabel: string;
  onConfirm: () => void;
  onClose: () => void;
}

/** Confirmation for destructive actions (AP-07/AP-09).
 *  Cancel keeps the default focus; the destructive button is not
 *  the first focusable element (the dialog focuses content first,
 *  which is the message area — buttons render after it). */
export default function ConfirmDialog({
  open,
  title,
  message,
  confirmLabel,
  onConfirm,
  onClose,
}: ConfirmDialogProps) {
  const { t } = useTranslation();
  return (
    <Dialog open={open} onClose={onClose} title={title} panelClassName="max-w-md">
      <p className="text-sm text-zinc-700 dark:text-zinc-300">{message}</p>
      <div className="mt-5 flex justify-end gap-2">
        <button
          type="button"
          onClick={onClose}
          className="rounded-md border border-zinc-300 px-4 py-2 text-sm font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
        >
          {t("common.cancel")}
        </button>
        <button
          type="button"
          onClick={() => {
            onConfirm();
            onClose();
          }}
          className="rounded-md bg-danger px-4 py-2 text-sm font-medium text-white hover:bg-danger/90"
        >
          {confirmLabel}
        </button>
      </div>
    </Dialog>
  );
}
