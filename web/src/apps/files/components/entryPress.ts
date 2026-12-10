import type { KeyboardEvent, MouseEvent } from "react";
import type { FileEntry } from "@/api/files";
import type { Selection } from "../hooks/useSelection";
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
};

/** Pointer handlers shared by the icon grid and the list. */
export function pressProps(entry: FileEntry, { selection, tapOpens, handlers, leaving }: EntriesViewProps) {
  return {
    onClick: (event: MouseEvent) => {
      event.stopPropagation();
      if (tapOpens && !(event.metaKey || event.ctrlKey)) handlers.onOpen(entry);
      else selection.click(entry.path, event);
    },
    onDoubleClick: () => !tapOpens && handlers.onOpen(entry),
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key !== "Enter") return;
      event.preventDefault();
      handlers.onOpen(entry);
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
