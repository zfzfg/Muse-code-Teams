import AgentInspector from "../components/AgentInspector";

/** Inspector column only; the sidebar (navigation + teams) is
 *  rendered by App next to this page (AP-10). */
export default function DashboardPage() {
  return (
    <main className="flex min-w-0 flex-1 flex-col bg-surface">
      <AgentInspector />
    </main>
  );
}
