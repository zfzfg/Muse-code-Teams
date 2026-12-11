import { beforeEach, describe, expect, it, vi } from "vitest";
import { makeAgent } from "../test/fixtures";
import type { AgentDelta } from "../types/api";

vi.mock("../lib/tauri", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/tauri")>();
  return {
    ...actual,
    getAgent: vi.fn(async (agentId: string) =>
      makeAgent({ agent_id: agentId, seq: 99, output: "reloaded-from-api" }),
    ),
  };
});

import { useAppStore } from "./useAppStore";
import { getAgent } from "../lib/tauri";

function delta(partial: Partial<AgentDelta>): AgentDelta {
  return {
    agent_id: "agent-1",
    item_id: "item-1",
    output_append: null,
    reasoning_append: null,
    status: null,
    seq_from: 1,
    seq: 1,
    ...partial,
  };
}

beforeEach(() => {
  vi.mocked(getAgent).mockClear();
  useAppStore.setState({
    agents: { "agent-1": makeAgent() },
    agentSeq: { "agent-1": 5 },
    agentActivity: {},
  });
});

describe("applyAgentDelta", () => {
  it("appends output and reasoning and advances seq", () => {
    useAppStore.getState().applyAgentDelta(
      delta({ seq_from: 6, seq: 6, output_append: "hello ", reasoning_append: "think " }),
    );
    const agent = useAppStore.getState().agents["agent-1"];
    expect(agent.output).toBe("hello ");
    expect(agent.reasoning).toBe("think ");
    expect(agent.seq).toBe(6);
    expect(useAppStore.getState().agentActivity["agent-1"].length).toBe(1);
  });

  it("caps output at 512k and reasoning at 256k (tail kept)", () => {
    useAppStore.setState({
      agents: {
        "agent-1": makeAgent({
          output: "o".repeat(512 * 1024),
          reasoning: "r".repeat(256 * 1024),
        }),
      },
    });
    useAppStore.getState().applyAgentDelta(
      delta({ seq_from: 6, seq: 6, output_append: "END", reasoning_append: "END" }),
    );
    const agent = useAppStore.getState().agents["agent-1"];
    expect(agent.output.length).toBe(512 * 1024);
    expect(agent.output.endsWith("END")).toBe(true);
    expect(agent.output.startsWith("o")).toBe(true);
    expect(agent.reasoning.length).toBe(256 * 1024);
    expect(agent.reasoning.endsWith("END")).toBe(true);
  });

  it("ignores stale deltas", () => {
    useAppStore.getState().applyAgentDelta(
      delta({ seq_from: 5, seq: 5, output_append: "stale" }),
    );
    expect(useAppStore.getState().agents["agent-1"].output).toBe("");
  });

  it("reloads the snapshot on a sequence gap", async () => {
    useAppStore.getState().applyAgentDelta(
      delta({ seq_from: 12, seq: 12, output_append: "partial" }),
    );
    await vi.waitFor(() => {
      expect(useAppStore.getState().agents["agent-1"].output).toBe("reloaded-from-api");
    });
    expect(getAgent).toHaveBeenCalledWith("agent-1");
  });
});
