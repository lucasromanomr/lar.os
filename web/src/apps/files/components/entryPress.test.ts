import { describe, expect, it, vi } from "vitest";
import type { FileEntry } from "@/api/files";
import type { EntriesViewProps } from "./entryPress";
import { pressProps } from "./entryPress";

const entry: FileEntry = { name: "a.txt", path: "Docs/a.txt", kind: "file", sizeBytes: 1, modified: "2026-12-10T12:00:00Z" };
const view = {
  entries: [entry], selected: [], tapOpens: false, handlers: {} as EntriesViewProps["handlers"],
  selection: { paths: new Set<string>(), click: vi.fn(), ensure: vi.fn(), clear: vi.fn() } as unknown as EntriesViewProps["selection"],
};

describe("pressProps", () => {
  it("marks items on their way to the Trash so they can fade out", () => {
    expect(pressProps(entry, view)["data-leaving"]).toBeUndefined();
    expect(pressProps(entry, { ...view, leaving: new Set(["Docs/a.txt"]) })["data-leaving"]).toBe(true);
  });
});
