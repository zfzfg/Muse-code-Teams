import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { PermissionRadio } from "./SpawnForms";

describe("PermissionRadio", () => {
  it("shows translated descriptions for every mode, never raw keys", () => {
    render(<PermissionRadio value="supervised" onChange={() => {}} name="perm" />);
    expect(screen.queryByText(/permission\./)).toBeNull();
    expect(screen.getByText(/Sandbox/i)).toBeInTheDocument();
  });
});
