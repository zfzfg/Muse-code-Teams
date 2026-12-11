import AgentInspector from "../components/AgentInspector";
import { useAppStore } from "../stores/useAppStore";

/** Inspector column only; the sidebar (navigation + teams) is
 *  rendered by App next to this page (AP-10). Keyed by the
 *  selected agent so per-agent UI state (scroll stick, steer
 *  draft) resets cleanly when switching agents (AP-11/AP-15). */
export default function DashboardPage() {
  const selectedAgentId = useAppStore((s) => s.selectedAgentId);
  return (
    <main className="flex min-w-0 flex-1 flex-col bg-surface">
      <AgentInspector key={selectedAgentId ?? "none"} />
    </main>
  );
}
