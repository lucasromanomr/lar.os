import type { FileEntry } from "@/api/files";
import { parentPath } from "./path";

/** One file opened on this device, newest first in the list. */
export type Recent = { path: string; openedAt: number };

/** How many files Recents remembers. */
export const MAX_RECENTS = 40;

/** The list after opening `path`: moved (or added) to the front, the oldest dropped past the cap. */
export function withOpened(recents: readonly Recent[], path: string, now: number): Recent[] {
  return [{ path, openedAt: now }, ...recents.filter((r) => r.path !== path)].slice(0, MAX_RECENTS);
}

/** Reads the stored list, ignoring anything malformed. */
export function parseRecents(raw: string | null): Recent[] {
  try {
    const value: unknown = JSON.parse(raw ?? "[]");
    if (!Array.isArray(value)) return [];
    return value
      .filter((r): r is Recent => typeof r === "object" && r !== null && typeof r.path === "string" && typeof r.openedAt === "number")
      .slice(0, MAX_RECENTS);
  } catch {
    return [];
  }
}

/** Folders to list to learn whether the files still exist, each once. */
export function recentFolders(recents: readonly Recent[]): string[] {
  return [...new Set(recents.map((r) => parentPath(r.path)))];
}

/** The recent files that still exist, newest first, from fresh listings of their folders. */
export function pickRecents(recents: readonly Recent[], listed: readonly FileEntry[]): FileEntry[] {
  const byPath = new Map(listed.map((e) => [e.path, e]));
  return recents.flatMap((r) => {
    const entry = byPath.get(r.path);
    return entry && entry.kind !== "dir" ? [entry] : [];
  });
}
