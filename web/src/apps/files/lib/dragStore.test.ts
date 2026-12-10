import { describe, expect, it } from "vitest";
import type { DragEvent } from "react";
import type { FileEntry } from "@/api/files";
import { canDropInto, draggedEntries, dropPlan, endDrag, startDrag } from "./dragStore";

const entry = (path: string, kind: FileEntry["kind"] = "file"): FileEntry => ({ name: path.split("/").pop() ?? path, path, kind, sizeBytes: 1, modified: "" });
const event = () => ({ dataTransfer: { effectAllowed: "", setData: () => undefined } }) as unknown as DragEvent;

describe("dragStore", () => {
  it("plans moves and copies of the dragged items", () => {
    startDrag([entry("Docs/a.txt"), entry("Docs/Photos", "dir")], event());
    expect(canDropInto("Media")).toBe(true);
    expect(dropPlan("Media", true)).toEqual([{ op: "copy", from: "Docs/a.txt" }, { op: "copy", from: "Docs/Photos" }]);
    // Their own folder changes nothing; a folder never lands inside itself.
    expect(canDropInto("Docs")).toBe(false);
    expect(dropPlan("Docs/Photos", false)).toEqual([{ op: "move", from: "Docs/a.txt" }]);
    endDrag();
    expect(draggedEntries()).toBeNull();
    expect(canDropInto("Media")).toBe(false);
  });
});
