// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { Activity, Settings } from "@/design/icons";
import { describe, expect, it, vi } from "vitest";
import type { Command } from "./commands";
import { CommandPalette } from "./CommandPalette";

const command = (id: string, title: string, run = vi.fn()): Command => ({ id, title, kind: "app", icon: Activity, tone: "teal", run });

describe("CommandPalette", () => {
  it("filters as you type and runs the highlighted command with Enter", () => {
    const monitor = command("monitor", "Monitor");
    const settings = { ...command("settings", "Settings"), icon: Settings };
    const onOpenChange = vi.fn();
    render(<CommandPalette open onOpenChange={onOpenChange} commands={[monitor, settings]} />);
    const input = screen.getByRole("combobox");
    expect(screen.getAllByRole("option")).toHaveLength(2);
    fireEvent.change(input, { target: { value: "sett" } });
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([expect.stringContaining("Settings")]);
    fireEvent.keyDown(input, { key: "Enter" });
    expect(settings.run).toHaveBeenCalledOnce();
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it("moves the highlight with the arrows, wrapping around", () => {
    const first = command("a", "Alpha");
    const second = command("b", "Beta");
    render(<CommandPalette open onOpenChange={vi.fn()} commands={[first, second]} />);
    const input = screen.getByRole("combobox");
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(screen.getByRole("option", { selected: true }).textContent).toContain("Beta");
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(first.run).toHaveBeenCalledOnce();
  });

  it("says when nothing matches", () => {
    render(<CommandPalette open onOpenChange={vi.fn()} commands={[command("a", "Alpha")]} />);
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "zzz" } });
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(screen.getByText("Nothing found.")).toBeTruthy();
  });
});
