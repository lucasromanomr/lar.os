import { useSyncExternalStore } from "react";
import { accountStore } from "../lib/accountStore";
import { parsePrefs, type FilesPrefs } from "../lib/filesPrefs";
import { withSort, type Sort } from "../lib/sort";

const prefs = accountStore("lar.files", parsePrefs, "lar.files");

/** The current prefs, for code outside React. */
export const filesPrefs = prefs.read;

/** Changes some prefs for this device; every open Files window and Settings follow at once. */
export function setFilesPrefs(change: Partial<FilesPrefs>): void {
  prefs.update((previous) => ({ ...previous, ...change }));
}

/** Change the current location only. A null sort restores its default. */
export function setLocationSort(location: string, sort: Sort | null): void {
  setFilesPrefs({ sorts: withSort(filesPrefs().sorts, location, sort) });
}

/** The Files prefs, re-rendering when they change. */
export function useFilesPrefs(): FilesPrefs {
  return useSyncExternalStore(prefs.subscribe, filesPrefs, filesPrefs);
}
