import { useCallback, useState } from "react";
import { requestChannel } from "@/lib/requestChannel";
import { type SearchShell, SearchPanel } from "./SearchPanel";
import { usePaletteShortcut } from "./usePaletteShortcut";

const openRequests = requestChannel<true>();

/** Opens the global search from a button or a gesture anywhere in the shell. */
export function openGlobalSearch(): void {
  openRequests.send(true);
}

/**
 * The global search of a shell (desktop or handheld): ⌘K or Ctrl+K toggles it, and
 * `openGlobalSearch` opens it from a search button or the home screen's pull-down.
 */
export function GlobalSearch(shell: SearchShell) {
  const [open, setOpen] = useState(false);
  usePaletteShortcut(useCallback(() => setOpen((v) => !v), []));
  openRequests.useRequests(() => setOpen(true));
  return open ? <SearchPanel shell={shell} onClose={() => setOpen(false)} /> : null;
}
