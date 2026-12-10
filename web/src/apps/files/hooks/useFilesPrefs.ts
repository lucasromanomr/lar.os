import { useSyncExternalStore } from "react";
import { parsePrefs, type FilesPrefs } from "../lib/filesPrefs";

const KEY = "lar.files";
const listeners = new Set<() => void>();

function read(): FilesPrefs {
  try {
    return parsePrefs(globalThis.localStorage?.getItem(KEY) ?? null);
  } catch {
    return parsePrefs(null); // storage blocked: defaults
  }
}

let prefs = read();

/** The current prefs, for code outside React. */
export function filesPrefs(): FilesPrefs {
  return prefs;
}

/** Changes some prefs for this device; every open Files window and Settings follow at once. */
export function setFilesPrefs(change: Partial<FilesPrefs>): void {
  prefs = { ...prefs, ...change };
  try {
    globalThis.localStorage?.setItem(KEY, JSON.stringify(prefs));
  } catch {
    // Still applies for this visit.
  }
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The Files prefs, re-rendering when they change. */
export function useFilesPrefs(): FilesPrefs {
  return useSyncExternalStore(subscribe, filesPrefs, filesPrefs);
}
