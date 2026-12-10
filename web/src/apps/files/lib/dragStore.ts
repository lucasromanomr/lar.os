// What is being dragged inside Files right now. Kept here rather than in `dataTransfer`
// because the browser hides that data until the drop, and targets must decide earlier whether
// they accept it. Only one drag happens at a time per tab.
import type { DragEvent } from "react";
import type { FileEntry } from "@/api/files";
import { pastePlan, type PasteStep } from "./clipboard";

/** Marks drags that come from Files, so the upload drop zone ignores them. */
export const DRAG_TYPE = "application/x-laros-files";

let dragging: readonly FileEntry[] | null = null;

/** Starts dragging `entries` (the selection, or the item under the pointer). */
export function startDrag(entries: readonly FileEntry[], event: DragEvent): void {
  dragging = entries;
  event.dataTransfer.effectAllowed = "copyMove";
  event.dataTransfer.setData(DRAG_TYPE, entries.map((e) => e.path).join("\n"));
}

export function endDrag(): void {
  dragging = null;
}

/** The items being dragged, or null. */
export function draggedEntries(): readonly FileEntry[] | null {
  return dragging;
}

/** What dropping the dragged items into `dir` does; empty when nothing would change. */
export function dropPlan(dir: string, copy: boolean): PasteStep[] {
  return dragging ? pastePlan({ mode: copy ? "copy" : "cut", entries: dragging }, dir) : [];
}

/** Whether the dragged items can land in `dir` (moving them there changes something). */
export function canDropInto(dir: string): boolean {
  return dropPlan(dir, false).length > 0;
}
