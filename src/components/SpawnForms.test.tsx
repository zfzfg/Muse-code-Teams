import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { SpawnAgentForm } from "./SpawnForms";
import { useAppStore } from "../stores/useAppStore";

beforeEach(() => {
  useAppStore.setState({ teams: [], settings: null, agents: {} });
});

describe("SpawnAgentForm validation", () => {
  it("shows a field error on the workspace when submitting without one", () => {
    render(<SpawnAgentForm />);
    fireEvent.change(screen.getByLabelText(/Prompt/), {
      target: { value: "Summarize this repo" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Agent starten|Start agent/i }));
    expect(screen.getByText(/Choose a workspace|Wähle ein Arbeitsverzeichnis/i)).toBeInTheDocument();
    const workspaceInput = screen.getByLabelText(/^(Arbeitsverzeichnis|Workspace)$/i);
    expect(workspaceInput).toHaveAttribute("aria-invalid", "true");
    expect(workspaceInput).toHaveAttribute("aria-describedby");
  });
});
