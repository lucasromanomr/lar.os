import { useSyncExternalStore } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { accountStore } from "../lib/accountStore";
import { parseRecents, pickRecents, recentFolders, withOpened } from "../lib/recents";
import { filesPrefs } from "./useFilesPrefs";

// The old, shared list has no owner. Never import it into a signed-in account.
const recents = accountStore("lar.files.recents", parseRecents);

/** Remembers a file only while Recents is enabled. */
export function recordOpened(entry: Pick<FileEntry, "path" | "kind">): void {
  if (entry.kind !== "dir" && filesPrefs().showRecents) {
    recents.update((items) => withOpened(items, entry.path, Date.now()));
  }
}

/** Forgets every recent file for this account on the device. */
export function clearRecents(): void {
  recents.update(() => []);
}

/** How many files Recents holds, re-rendering when it changes. */
export function useRecentCount(active = true): number {
  return useSyncExternalStore(recents.subscribe, () => active ? recents.read().length : 0);
}

/** Fresh entries for the recent files that still exist; their folders are listed once each. */
export async function loadRecents(): Promise<FileEntry[]> {
  if (!filesPrefs().showRecents) return [];
  const snapshot = recents.read();
  const listings = await Promise.allSettled(recentFolders(snapshot).map((dir) => filesApi.list(dir)));
  const listed = listings.flatMap((l) => (l.status === "fulfilled" ? l.value.entries : []));
  return pickRecents(snapshot, listed);
}
