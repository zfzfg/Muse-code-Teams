import { useEffect, useRef, useState } from "react";
import { useAppStore } from "../stores/useAppStore";
import i18n from "../i18n";

const BUCKETS = 5;

function bucketHeights(stamps: number[]): number[] {
  const now = Date.now();
  const counts = new Array<number>(BUCKETS).fill(0);
  for (const ts of stamps) {
    const ageSec = Math.floor((now - ts) / 1000);
    if (ageSec < 0 || ageSec >= BUCKETS) continue;
    counts[BUCKETS - 1 - ageSec] += 1;
  }
  const max = Math.max(1, ...counts);
  return counts.map((c) => (c === 0 ? 1 : 3 + Math.round((c / max) * 7)));
}

/** Screen-reader label updated every 5 s (never per delta). */
export function useLastActivityLabel(agentId: string): string | undefined {
  const [label, setLabel] = useState<string | undefined>(undefined);
  useEffect(() => {
    const compute = () => {
      const stamps = useAppStore.getState().agentActivity[agentId] ?? [];
      const last = stamps[stamps.length - 1];
      if (!last) {
        setLabel(undefined);
        return;
      }
      const seconds = Math.max(0, Math.floor((Date.now() - last) / 1000));
      setLabel(i18n.t("inspector.lastActivityAgo", { count: seconds }));
    };
    compute();
    const timer = window.setInterval(compute, 5000);
    return () => window.clearInterval(timer);
  }, [agentId]);
  return label;
}

/**
 * Signature element (AP-12): a 5-bar waveform of the real delta
 * rate over the last 5 seconds. Flat line when idle; one short
 * blink per coalesced delta batch (max ~4/s because the bridge
 * coalesces at 50 ms and this component only re-renders on store
 * changes, still no permanent pulse).
 */
export default function ActivityIndicator({ agentId }: { agentId: string }) {
  const stamps = useAppStore((s) => s.agentActivity[agentId]);
  const lastTs = stamps?.[stamps.length - 1] ?? 0;
  const [flash, setFlash] = useState(false);
  const firstRef = useRef(true);

  useEffect(() => {
    if (firstRef.current) {
      firstRef.current = false;
      return;
    }
    if (typeof window !== "undefined") {
      const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
      if (reduced) return;
    }
    const raf = window.requestAnimationFrame(() => setFlash(true));
    const timer = window.setTimeout(() => setFlash(false), 120);
    return () => {
      window.cancelAnimationFrame(raf);
      window.clearTimeout(timer);
    };
  }, [lastTs]);

  const heights = bucketHeights(stamps ?? []);
  const activityLabel = useLastActivityLabel(agentId);
  return (
    <span
      aria-hidden
      title={activityLabel}
      className="inline-flex shrink-0 items-end text-live"
      style={{ opacity: flash ? 1 : 0.55, transition: "opacity 120ms ease" }}
    >
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden>
        {heights.map((h, i) => (
          <rect key={i} x={i * 2 + 0.5} y={11 - h} width="1.2" height={h} rx="0.6" fill="currentColor" />
        ))}
      </svg>
    </span>
  );
}
