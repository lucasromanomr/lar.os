// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { Activity, Folder, Settings } from "@/design/icons";
import { describe, expect, it, vi } from "vitest";
import type { Command } from "./commands";
import { CommandPalette, type ResultGroup } from "./CommandPalette";
import { rank } from "./rank";

const command = (id: string, title: string, run = vi.fn()): Command => ({ id, title, kind: "app", icon: Activity, tone: "teal", run });

/** The palette with local ranking, as SearchPanel wires it. */
function Harness({ commands, extra = [], onOpenChange = vi.fn(), loading = false }: { commands: Command[]; extra?: ResultGroup[]; onOpenChange?: (open: boolean) => void; loading?: boolean }) {
  const [query, setQuery] = useState("");
  return <CommandPalette onOpenChange={onOpenChange} query={query} onQuery={setQuery} groups={[{ id: "local", items: rank(commands, query) }, ...extra]} loading={loading} />;
}

describe("CommandPalette", () => {
  it("filters as you type and runs the highlighted command with Enter", () => {
    const monitor = command("monitor", "Monitor");
    const settings = { ...command("settings", "Settings"), icon: Settings };
    const onOpenChange = vi.fn();
    render(<Harness commands={[monitor, settings]} onOpenChange={onOpenChange} />);
    const input = screen.getByRole("combobox");
    expect(screen.getAllByRole("option")).toHaveLength(2);
    fireEvent.change(input, { target: { value: "sett" } });
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([expect.stringContaining("Settings")]);
    fireEvent.keyDown(input, { key: "Enter" });
    expect(settings.run).toHaveBeenCalledOnce();
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it("moves the highlight with the arrows across groups, wrapping around", () => {
    const first = command("a", "Alpha");
    const file: Command = { ...command("file:docs", "Docs"), kind: "folder", icon: Folder, subtitle: "Home" };
    render(<Harness commands={[first]} extra={[{ id: "files", label: "Files", items: [file] }]} />);
    const input = screen.getByRole("combobox");
    expect(screen.getByRole("group", { name: "Files" })).toBeTruthy();
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(screen.getByRole("option", { selected: true }).textContent).toContain("Docs");
    fireEvent.keyDown(input, { key: "Enter" });
    expect(file.run).toHaveBeenCalledOnce();
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(first.run).toHaveBeenCalledOnce();
  });

  it("says when nothing matches", () => {
    render(<Harness commands={[command("a", "Alpha")]} />);
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "zzz" } });
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(screen.getByText("Nothing found.")).toBeTruthy();
  });

  it("shows a spinner and no empty message while loading", () => {
    render(<CommandPalette onOpenChange={vi.fn()} query="zz" onQuery={vi.fn()} groups={[]} loading />);
    expect(screen.getByRole("status").textContent).toBe("Searching…");
    expect(screen.queryByText("Nothing found.")).toBeNull();
  });
});
