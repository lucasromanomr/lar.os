// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { filesApi, type FileEntry } from "@/api/files";
import { setLocationSort } from "../../hooks/useFilesPrefs";
import type { Selection } from "../../hooks/useSelection";
import type { EntryHandlers } from "../entryMenu";
import { ColumnView } from "./ColumnView";

const item = (path: string, kind: FileEntry["kind"] = "file"): FileEntry => ({ name: path.split("/").pop() ?? path, path, kind, sizeBytes: 2048, modified: "2026-12-10T00:00:00Z" });
const selection: Selection = { selecting: false, begin: vi.fn(), done: vi.fn(), paths: new Set(), click: vi.fn(), ensure: vi.fn(), clear: vi.fn() };
const handlers = { onOpen: vi.fn(), isPinned: () => false, stopNetworkFor: () => undefined } as unknown as EntryHandlers;

describe("ColumnView", () => {
  it("lists the parent folder with the way down marked, and opens folders on one click", async () => {
    vi.spyOn(filesApi, "list").mockResolvedValue({ path: "", entries: [item("Docs", "dir"), item("Media", "dir")] } as never);
    setLocationSort("", { key: "name", ascending: false });
    const onOpenDir = vi.fn();
    const entries = [item("Docs/Taxes", "dir"), item("Docs/a.txt")];
    render(<ColumnView path="Docs" entries={entries} selection={selection} selected={[]} tapOpens={false} handlers={handlers} onOpenDir={onOpenDir} />);

    const parent = await screen.findByRole("button", { name: /Docs/ });
    expect(screen.getAllByRole("button")[0]?.textContent).toContain("Media");
    expect(parent.getAttribute("aria-current")).toBe("location");
    fireEvent.click(screen.getByRole("button", { name: /Media/ }));
    expect(onOpenDir).toHaveBeenCalledWith("Media");

    fireEvent.click(screen.getByRole("button", { name: /Taxes/ }));
    expect(handlers.onOpen).toHaveBeenCalledWith(entries[0]);
    fireEvent.click(screen.getByRole("button", { name: /a\.txt/ }));
    expect(selection.click).toHaveBeenCalled();
  });

  it("previews the one selected file", () => {
    vi.spyOn(filesApi, "list").mockResolvedValue({ path: "", entries: [] } as never);
    const file = item("notes.md");
    render(<ColumnView path="" entries={[file]} selection={selection} selected={[file]} tapOpens={false} handlers={handlers} onOpenDir={vi.fn()} />);
    expect(screen.getByRole("complementary", { name: "notes.md" }).textContent).toContain("2 KB");
  });
});
