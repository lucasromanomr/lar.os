import type { KeyboardEvent } from "react";
import type { FileEntry } from "@/api/files";
import type { EntryHandlers } from "../components/entryMenu";
import { parentPath } from "../lib/path";
import type { HistoryNav } from "./useHistoryNav";

export type FolderKeyActions = {
  path: string;
  selected: FileEntry[];
  nav: HistoryNav;
  handlers: Pick<EntryHandlers, "onOpen" | "onTrash" | "onCopy" | "onCut" | "onDuplicate" | "onInfo">;
  /** Present when the clipboard holds something. */
  paste?: () => void;
};

/** ⌘/Ctrl + letter shortcuts on the selection: copy, cut, duplicate, Get Info, paste. */
function letterAction({ selected, handlers, paste }: FolderKeyActions, key: string): (() => void) | null {
  const single = selected.length === 1 ? selected[0] : undefined;
  const any = selected.length > 0;
  switch (key.toLowerCase()) {
    case "c": return any ? () => handlers.onCopy(selected) : null;
    case "x": return any ? () => handlers.onCut(selected) : null;
    case "d": return any ? () => handlers.onDuplicate(selected) : null;
    case "i": return single ? () => handlers.onInfo(single) : null;
    case "v": return paste ?? null;
    default: return null;
  }
}

/**
 * Finder-like shortcuts for the folder content. Returns the onKeyDown handler. Enter is left to
 * the focused button (an item opens itself, a column header sorts).
 */
export function folderKeyHandler(actions: FolderKeyActions) {
  const { path, selected, nav, handlers } = actions;
  return (event: KeyboardEvent) => {
    const mod = event.metaKey || event.ctrlKey;
    const single = selected.length === 1 ? selected[0] : undefined;
    const letter = mod && !event.altKey && !event.shiftKey ? letterAction(actions, event.key) : null;
    let handled = true;
    if (selected.length > 0 && (event.key === "Delete" || (mod && event.key === "Backspace"))) handlers.onTrash(selected);
    else if (letter) letter();
    else if (mod && event.key === "ArrowUp" && path) nav.go({ kind: "dir", path: parentPath(path) });
    else if (mod && event.key === "ArrowDown" && single) handlers.onOpen(single);
    else if (mod && event.key === "[") nav.goBack();
    else if (mod && event.key === "]") nav.goForward();
    else handled = false;
    if (handled) event.preventDefault();
  };
}
