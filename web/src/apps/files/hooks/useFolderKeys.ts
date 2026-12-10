import type { KeyboardEvent } from "react";
import type { FileEntry } from "@/api/files";
import { parentPath } from "../lib/path";
import type { HistoryNav } from "./useHistoryNav";

export type FolderKeyActions = {
  path: string;
  selected: FileEntry[];
  nav: HistoryNav;
  open: (entry: FileEntry) => void;
  trash: (entries: FileEntry[]) => void;
};

/** Finder-like shortcuts for the folder content. Returns the onKeyDown handler. */
export function folderKeyHandler({ path, selected, nav, open, trash }: FolderKeyActions) {
  return (event: KeyboardEvent) => {
    const mod = event.metaKey || event.ctrlKey;
    const single = selected.length === 1 ? selected[0] : undefined;
    let handled = true;
    if (event.key === "Enter" && single) open(single);
    else if (selected.length > 0 && (event.key === "Delete" || (mod && event.key === "Backspace"))) trash(selected);
    else if (mod && event.key === "ArrowUp" && path) nav.go({ kind: "dir", path: parentPath(path) });
    else if (mod && event.key === "ArrowDown" && single) open(single);
    else if (mod && event.key === "[") nav.goBack();
    else if (mod && event.key === "]") nav.goForward();
    else handled = false;
    if (handled) event.preventDefault();
  };
}
