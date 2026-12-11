import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import SettingsPage from "./SettingsPage";
import { useAppStore } from "../stores/useAppStore";
import { makeSettings } from "../test/fixtures";

describe("SettingsPage", () => {
  it("renders the form when settings are already loaded on mount", () => {
    useAppStore.setState({ settings: makeSettings() });
    render(<SettingsPage />);
    expect(screen.getByLabelText(/Muse/i, { selector: "input" })).toBeInTheDocument();
  });
});
