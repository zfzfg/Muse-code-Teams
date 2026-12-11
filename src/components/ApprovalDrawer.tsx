import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../stores/useAppStore";
import { answerUserInput, decideApproval } from "../lib/tauri";
import type { ApprovalItem, UserInputAnswer } from "../types/api";

function isAllowDecision(decision: string | null): boolean {
  return (
    decision === "approved" ||
    decision === "approvedForSession" ||
    decision === "approvedPolicyAmendment"
  );
}

function ApprovalCard({ item }: { item: ApprovalItem }) {
  const { t } = useTranslation();
  const refreshPending = useAppStore((s) => s.refreshPending);
  const loadAll = useAppStore((s) => s.loadAll);
  const [feedback, setFeedback] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const decide = async (choiceId: string, allow: boolean) => {
    setBusy(true);
    setError(null);
    try {
      await decideApproval(item.id, choiceId, allow, feedback.trim() || null);
      await refreshPending();
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <article className="rounded-lg border border-amber-300 bg-amber-50 p-3 dark:border-amber-800 dark:bg-amber-950/50">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-bold">
          {t("approvals.toolCall")}
          {item.tool_name ? <span className="ml-2 font-mono text-xs font-semibold">{item.tool_name}</span> : null}
        </h3>
        <span className="font-mono text-[11px] text-zinc-500 dark:text-zinc-400">{item.id.slice(0, 8)}…</span>
      </div>
      {item.subject_summary ? (
        <p className="mt-1.5 whitespace-pre-wrap break-words font-mono text-xs leading-relaxed">{item.subject_summary}</p>
      ) : null}
      {item.reviewer_reason ? (
        <p className="mt-1.5 text-xs italic text-zinc-600 dark:text-zinc-300">
          {t("approvals.reviewerReason")}: {item.reviewer_reason}
        </p>
      ) : null}
      <label className="mt-2 block">
        <span className="sr-only">{t("approvals.feedbackPlaceholder")}</span>
        <input
          type="text"
          value={feedback}
          onChange={(e) => setFeedback(e.target.value)}
          placeholder={t("approvals.feedbackPlaceholder")}
          className="w-full rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-sm outline-none focus:border-sky-500 dark:border-zinc-700 dark:bg-zinc-900"
        />
      </label>
      {error ? (
        <p className="mt-2 text-sm text-red-600 dark:text-red-400" role="alert">{error}</p>
      ) : null}
      <div className="mt-2.5 flex flex-wrap gap-2">
        {item.choices.map((choice) => {
          const allow = isAllowDecision(choice.decision);
          return (
            <button
              key={choice.choice_id}
              type="button"
              disabled={busy}
              onClick={() => void decide(choice.choice_id, allow)}
              className={`rounded-md px-3 py-1.5 text-sm font-medium text-white disabled:opacity-50 ${
                allow ? "bg-emerald-600 hover:bg-emerald-500" : "bg-red-600 hover:bg-red-500"
              }`}
            >
              {choice.label || choice.choice_id}
            </button>
          );
        })}
      </div>
    </article>
  );
}

function questionSelectionMode(question: unknown): string {
  const q = question as { selection?: unknown };
  if (typeof q.selection === "string") return q.selection;
  if (q.selection && typeof q.selection === "object") {
    const sel = q.selection as { kind?: string; mode?: string };
    return sel.kind ?? sel.mode ?? "single";
  }
  return "single";
}

function questionOptions(question: unknown): string[] {
  const q = question as { options?: Array<{ label?: string }> };
  return (q.options ?? []).map((o) => o.label ?? "").filter(Boolean);
}

function UserInputCard({ itemId, agentId, questions }: { itemId: string; agentId: string; questions: unknown[] }) {
  const { t } = useTranslation();
  const refreshPending = useAppStore((s) => s.refreshPending);
  const [answers, setAnswers] = useState<Record<string, UserInputAnswer>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const setAnswer = (questionId: string, patch: Partial<UserInputAnswer>) =>
    setAnswers((prev) => ({ ...prev, [questionId]: { ...prev[questionId], ...patch, questionId } }));

  const submit = async () => {
    const finalAnswers: UserInputAnswer[] = questions.map((q) => {
      const question = q as { id: string };
      const current = answers[question.id] ?? { questionId: question.id };
      return current;
    });
    const valid = finalAnswers.every(
      (a) => a.selectedLabel || (a.selectedLabels && a.selectedLabels.length > 0) || a.freeText?.trim(),
    );
    if (!valid) {
      setError(t("approvals.answerAllRequired"));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await answerUserInput(itemId, finalAnswers);
      await refreshPending();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <article className="rounded-lg border border-sky-300 bg-sky-50 p-3 dark:border-sky-800 dark:bg-sky-950/50">
      <h3 className="text-sm font-bold">
        {t("approvals.title")}
        <span className="ml-2 font-mono text-xs font-semibold">{agentId.slice(0, 8)}…</span>
      </h3>
      <div className="mt-2 space-y-3">
        {questions.map((raw, index) => {
          const question = raw as { id: string; header?: string; question: string };
          const mode = questionSelectionMode(raw);
          const options = questionOptions(raw);
          const current = answers[question.id];
          return (
            <fieldset key={question.id ?? index}>
              <legend className="text-sm font-medium">
                {question.header ? `${question.header} — ` : ""}
                {question.question}
              </legend>
              <div className="mt-1 space-y-1">
                {options.map((label) =>
                  mode === "multiple" ? (
                    <label key={label} className="flex items-center gap-2 text-sm">
                      <input
                        type="checkbox"
                        checked={current?.selectedLabels?.includes(label) ?? false}
                        onChange={(e) => {
                          const prev = current?.selectedLabels ?? [];
                          const next = e.target.checked
                            ? [...prev, label]
                            : prev.filter((l) => l !== label);
                          setAnswer(question.id, { selectedLabels: next, selectedLabel: undefined });
                        }}
                      />
                      {label}
                    </label>
                  ) : (
                    <label key={label} className="flex items-center gap-2 text-sm">
                      <input
                        type="radio"
                        name={`q-${itemId}-${question.id}`}
                        checked={current?.selectedLabel === label}
                        onChange={() => setAnswer(question.id, { selectedLabel: label, selectedLabels: undefined })}
                      />
                      {label}
                    </label>
                  ),
                )}
              </div>
              <input
                type="text"
                value={current?.freeText ?? ""}
                onChange={(e) => setAnswer(question.id, { freeText: e.target.value })}
                placeholder={t("approvals.freeTextPlaceholder")}
                className="mt-1.5 w-full rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-sm outline-none focus:border-sky-500 dark:border-zinc-700 dark:bg-zinc-900"
              />
              <input
                type="text"
                value={current?.note ?? ""}
                onChange={(e) => setAnswer(question.id, { note: e.target.value })}
                placeholder={t("approvals.notePlaceholder")}
                className="mt-1.5 w-full rounded-md border border-zinc-300 bg-white px-2.5 py-1.5 text-sm outline-none focus:border-sky-500 dark:border-zinc-700 dark:bg-zinc-900"
              />
            </fieldset>
          );
        })}
      </div>
      {error ? (
        <p className="mt-2 text-sm text-red-600 dark:text-red-400" role="alert">{error}</p>
      ) : null}
      <button
        type="button"
        disabled={busy}
        onClick={() => void submit()}
        className="mt-2.5 rounded-md bg-sky-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-sky-500 disabled:opacity-50"
      >
        {t("approvals.submitAnswers")}
      </button>
    </article>
  );
}

export default function ApprovalDrawer() {
  const { t } = useTranslation();
  const open = useAppStore((s) => s.approvalsOpen);
  const setOpen = useAppStore((s) => s.setApprovalsOpen);
  const pending = useAppStore((s) => s.pending);
  const count = pending.approvals.length + pending.user_inputs.length;

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-40 flex justify-end" role="dialog" aria-modal="true" aria-label={t("approvals.title")}>
      <button
        type="button"
        aria-label={t("common.close")}
        className="flex-1 cursor-default bg-black/40"
        onClick={() => setOpen(false)}
      />
      <aside className="nice-scroll flex w-full max-w-md flex-col overflow-y-auto border-l border-zinc-200 bg-white shadow-2xl dark:border-zinc-800 dark:bg-zinc-900">
        <div className="flex items-center justify-between border-b border-zinc-200 px-4 py-3 dark:border-zinc-800">
          <h2 className="text-base font-bold">
            {t("approvals.title")}
            {count > 0 ? <span className="ml-2 rounded-full bg-amber-500 px-2 py-0.5 text-xs font-bold text-white">{count}</span> : null}
          </h2>
          <button
            type="button"
            onClick={() => setOpen(false)}
            className="rounded-md px-2 py-1 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
            aria-label={t("common.close")}
          >
            ✕
          </button>
        </div>
        <div className="space-y-3 p-3">
          {count === 0 ? (
            <p className="py-8 text-center text-sm text-zinc-500 dark:text-zinc-400">{t("approvals.empty")}</p>
          ) : null}
          {pending.approvals.map((item) => (
            <ApprovalCard key={item.id} item={item} />
          ))}
          {pending.user_inputs.map((item) => (
            <UserInputCard
              key={item.id}
              itemId={item.id}
              agentId={item.agent_id}
              questions={Array.isArray(item.questions) ? item.questions : []}
            />
          ))}
        </div>
      </aside>
    </div>
  );
}
