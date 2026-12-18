import type { DragEvent, KeyboardEvent, MouseEvent } from "react";
import { dropTargetProps } from "@/design";
import type { FileEntry } from "@/api/files";
import type { DropInto } from "../hooks/useDropInto";
import type { Selection } from "../hooks/useSelection";
import { endDrag, startDrag } from "../lib/dragStore";
import type { EntryHandlers } from "./entryMenu";

export type EntriesViewProps = {
  entries: FileEntry[];
  selection: Selection;
  selected: FileEntry[];
  /** Touch screens open on a single tap, like iOS; mice select on click and open on double. */
  tapOpens: boolean;
  handlers: EntryHandlers;
  /** Items on their way to the Trash: they fade out while the server moves them. */
  leaving?: ReadonlySet<string>;
  /** Folders accept dragged items; absent where dropping makes no sense. */
  drop?: DropInto;
};

/** Pointer handlers shared by the icon grid and the list. */
export function pressProps(entry: FileEntry, { selection, selected, tapOpens, handlers, leaving, drop }: EntriesViewProps) {
  return {
    draggable: true,
    // Dragging a selected item drags the whole selection, as in Finder.
    onDragStart: (event: DragEvent) => startDrag(selection.paths.has(entry.path) ? selected : [entry], event),
    onDragEnd: endDrag,
    ...dropTargetProps(entry.kind === "dir" ? drop?.folder(entry.path) : undefined),
    onClick: (event: MouseEvent) => {
      event.stopPropagation();
      if (tapOpens && !selection.selecting && !(event.metaKey || event.ctrlKey)) handlers.onOpen(entry);
      else selection.click(entry.path, event);
    },
    onDoubleClick: () => !tapOpens && !selection.selecting && handlers.onOpen(entry),
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key !== "Enter") return;
      event.preventDefault();
      if (selection.selecting) selection.click(entry.path);
      else handlers.onOpen(entry);
    },
    onContextMenu: (event: MouseEvent) => {
      event.stopPropagation();
      selection.ensure(entry.path);
    },
    "aria-pressed": selection.paths.has(entry.path),
    "data-path": entry.path,
    "data-leaving": leaving?.has(entry.path) || undefined,
  };
}
