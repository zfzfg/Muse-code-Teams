import AgentTree from "../components/AgentTree";
import AgentInspector from "../components/AgentInspector";
import { DelegateForm, SpawnAgentForm } from "../components/SpawnForms";

export default function DashboardPage() {
  return (
    <div className="flex min-h-0 flex-1">
      <aside className="flex w-[400px] shrink-0 flex-col border-r border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900 max-lg:w-[320px]">
        <AgentTree />
        <div className="nice-scroll max-h-[55vh] shrink-0 overflow-y-auto">
          <SpawnAgentForm />
          <DelegateForm />
        </div>
      </aside>
      <main className="flex min-w-0 flex-1 flex-col bg-zinc-50 dark:bg-zinc-950">
        <AgentInspector />
      </main>
    </div>
  );
}
