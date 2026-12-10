import { useSyncExternalStore } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { parseRecents, pickRecents, recentFolders, withOpened, type Recent } from "../lib/recents";

// Device-local, like Finder's Recents on each Mac: what this browser opened.
const KEY = "lar.files.recents";
const listeners = new Set<() => void>();

function read(): Recent[] {
  try {
    return parseRecents(globalThis.localStorage?.getItem(KEY) ?? null);
  } catch {
    return [];
  }
}

let recents = read();

function save(next: Recent[]): void {
  recents = next;
  try {
    globalThis.localStorage?.setItem(KEY, JSON.stringify(next));
  } catch {
    // Still kept for this visit.
  }
  for (const listener of listeners) listener();
}

/** Remembers that a file was opened. */
export function recordOpened(entry: Pick<FileEntry, "path" | "kind">): void {
  if (entry.kind !== "dir") save(withOpened(recents, entry.path, Date.now()));
}

/** Forgets every recent file. */
export function clearRecents(): void {
  save([]);
}

/** How many files Recents holds, re-rendering when it changes. */
export function useRecentCount(): number {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => recents.length,
  );
}

/** Fresh entries for the recent files that still exist; their folders are listed once each. */
export async function loadRecents(): Promise<FileEntry[]> {
  const snapshot = recents;
  const listings = await Promise.allSettled(recentFolders(snapshot).map((dir) => filesApi.list(dir)));
  const listed = listings.flatMap((l) => (l.status === "fulfilled" ? l.value.entries : []));
  return pickRecents(snapshot, listed);
}
