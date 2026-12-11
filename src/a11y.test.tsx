import { render } from "@testing-library/react";
import axe from "axe-core";
import { beforeEach, describe, expect, it } from "vitest";
import DashboardPage from "./pages/DashboardPage";
import ActivityPage from "./pages/ActivityPage";
import SettingsPage from "./pages/SettingsPage";
import AgentTree from "./components/AgentTree";
import { useAppStore } from "./stores/useAppStore";
import { makeAgent, makeSettings } from "./test/fixtures";

async function noSeriousViolations(container: HTMLElement) {
  const results = await axe.run(container, {
    resultTypes: ["violations"],
  });
  const serious = results.violations.filter(
    (v) => v.impact === "serious" || v.impact === "critical",
  );
  expect(serious, JSON.stringify(serious.map((v) => ({ id: v.id, nodes: v.nodes.length })), null, 2)).toEqual([]);
}

beforeEach(() => {
  const agent = makeAgent({
    output: "Working on it.\n",
    reasoning: "Plan the steps.\n",
    timeline: [
      {
        id: "r1",
        kind: "reasoning",
        text: "Plan the steps.\n",
        status: null,
        name: null,
        summary: null,
        at: "2026-01-01T00:00:00Z",
      },
      {
        id: "t1",
        kind: "tool",
        text: "",
        status: "completed",
        name: "shell",
        summary: "ls",
        at: "2026-01-01T00:00:00Z",
      },
      {
        id: "o1",
        kind: "output",
        text: "Working on it.\n",
        status: null,
        name: null,
        summary: null,
        at: "2026-01-01T00:00:00Z",
      },
    ],
  });
  useAppStore.setState({
    teams: [
      {
        id: "team-1",
        name: "Example team",
        goal: null,
        workspace: "C:\\work\\project",
        permission_mode: "supervised",
        created_at: "2026-01-01T00:00:00Z",
      },
    ],
    agents: { "agent-1": agent },
    agentSeq: { "agent-1": 0 },
    agentActivity: {},
    selectedAgentId: "agent-1",
    settings: makeSettings(),
    audit: [
      {
        id: "audit-1",
        at: "2026-01-01T00:00:00Z",
        source: "external",
        tool: "mct_list_agents",
        agent_id: "agent-1",
        team_id: "team-1",
        duration_ms: 3,
        success: true,
        message: null,
      },
    ],
    pending: { approvals: [], user_inputs: [] },
    loaded: true,
  });
});

describe("axe accessibility (serious/critical = 0)", () => {
  it("Dashboard (tree + inspector timeline)", async () => {
    const { container } = render(
      <div className="flex">
        <AgentTree />
        <DashboardPage />
      </div>,
    );
    await noSeriousViolations(container);
  });

  it("Activity page", async () => {
    const { container } = render(<ActivityPage />);
    await noSeriousViolations(container);
  });

  it("Settings page", async () => {
    const { container } = render(<SettingsPage />);
    await noSeriousViolations(container);
  });
});
