import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { makeAgent, makeSettings } from "../test/fixtures";

vi.mock("../lib/tauri", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lib/tauri")>();
  return {
    ...actual,
    stopAllAgents: vi.fn(async () => undefined),
  };
});

import HeaderBar from "./HeaderBar";
import { useAppStore } from "../stores/useAppStore";
import { stopAllAgents } from "../lib/tauri";

beforeEach(() => {
  vi.mocked(stopAllAgents).mockClear();
  useAppStore.setState({
    mcpEnabled: true,
    mcpPort: 47821,
    settings: makeSettings(),
    agents: { "agent-1": makeAgent() },
    pending: { approvals: [], user_inputs: [] },
  });
});

describe("HeaderBar stop-all", () => {
  it("requires confirmation before calling stopAllAgents", async () => {
    render(<HeaderBar />);
    // Overflow menu (aria-label is the stopAll label in this header).
    fireEvent.click(screen.getByRole("button", { name: /^(Alle stoppen|Stop all)$/i }));
    fireEvent.click(screen.getByRole("menuitem", { name: /^(Alle stoppen|Stop all)$/i }));
    expect(screen.getByText(/laufenden Agenten stoppen|running agent/i)).toBeInTheDocument();
    expect(stopAllAgents).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: /1 Agenten stoppen|1 agent/i }));
    await waitFor(() => expect(stopAllAgents).toHaveBeenCalledTimes(1));
  });
});
