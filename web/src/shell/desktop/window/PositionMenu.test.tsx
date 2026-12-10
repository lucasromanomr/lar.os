// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { PositionMenu } from "./PositionMenu";

function open() {
  const trigger = screen.getByRole("button", { name: "Window position" });
  fireEvent.keyDown(trigger, { key: "Enter" });
}

describe("PositionMenu", () => {
  it("offers every position and snaps to the chosen one", async () => {
    const onSnap = vi.fn();
    render(<PositionMenu zone={null} onSnap={onSnap} onRestore={vi.fn()} />);
    open();
    expect(await screen.findAllByRole("menuitemcheckbox")).toHaveLength(12);
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "Left half" }));
    expect(onSnap).toHaveBeenCalledWith("left");
  });

  it("marks the current zone and restores a snapped window", async () => {
    const onRestore = vi.fn();
    render(<PositionMenu zone="right" onSnap={vi.fn()} onRestore={onRestore} />);
    open();
    const right = await screen.findByRole("menuitemcheckbox", { name: "Right half" });
    expect(right.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(screen.getByRole("menuitem", { name: "Restore" }));
    expect(onRestore).toHaveBeenCalled();
  });
});
