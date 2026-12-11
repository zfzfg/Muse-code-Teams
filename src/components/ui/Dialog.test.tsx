import { useState } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import Dialog from "./Dialog";

function Opener() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Open dialog
      </button>
      <Dialog open={open} onClose={() => setOpen(false)} title="Test title">
        <input aria-label="first field" />
        <button type="button">Inner action</button>
      </Dialog>
    </>
  );
}

describe("Dialog", () => {
  it("focuses the first content control, closes on Escape and returns focus", async () => {
    render(<Opener />);
    const opener = screen.getByText("Open dialog");
    opener.focus();
    fireEvent.click(opener);

    const dialog = document.querySelector("dialog");
    expect(dialog?.open).toBe(true);
    expect(document.activeElement).toBe(screen.getByLabelText("first field"));

    fireEvent.keyDown(dialog as HTMLElement, { key: "Escape" });
    await waitFor(() => expect(dialog?.open).toBe(false));
    await waitFor(() => expect(document.activeElement).toBe(opener));
  });

  it("calls onClose on Escape and backdrop click", () => {
    const onClose = vi.fn();
    const { container } = render(
      <Dialog open onClose={onClose} title="T">
        <p>body</p>
      </Dialog>,
    );
    const dialog = container.querySelector("dialog") as HTMLElement;
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
    fireEvent.click(dialog);
    expect(onClose).toHaveBeenCalledTimes(2);
  });
});
