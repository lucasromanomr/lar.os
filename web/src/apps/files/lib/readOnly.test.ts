import { describe, expect, it, vi } from "vitest";
import type { EntryHandlers } from "../components/entryMenu";
import { entryItems } from "../components/entryMenu";
import { readOnlyHandlers } from "./readOnly";

const entry = { name: "a.txt", path: "::1/a.txt", kind: "file", sizeBytes: 1, modified: "2026-12-11T00:00:00Z" } as const;

function handlers(): EntryHandlers {
  const f = vi.fn();
  return {
    onOpen: f, onDownload: f, onRename: f, onTrash: f, onShare: f, onInfo: f, onVersions: f, onOpenWith: f, onTags: f, onDuplicate: f, onCompress: f,
    onExtract: f, onCopy: f, onCopyPaths: f, onCut: f, onPasteInto: f, onShareNetwork: f, onAddToSidebar: f, isPinned: () => false, stopNetworkFor: () => undefined,
  };
}

describe("readOnlyHandlers", () => {
  it("keeps reading actions and drops every change from the menu", () => {
    const base = handlers();
    const locked = readOnlyHandlers(base);
    const labels = entryItems(entry, [], locked).flatMap((item) => ("label" in item ? [item.label] : []));
    expect(labels).toContain("Download");
    expect(labels).toContain("Copy");
    expect(labels).toContain("Copy Path");
    expect(labels).not.toContain("Previous Versions…");
    expect(labels).not.toContain("Rename…");
    expect(labels).not.toContain("Move to Trash");
    expect(locked.onPasteInto).toBeUndefined();
    locked.onTrash([entry]);
    expect(base.onTrash).not.toHaveBeenCalled();
  });
});
