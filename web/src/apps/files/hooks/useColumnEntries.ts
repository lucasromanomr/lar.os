import { useEffect, useMemo, useState } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { isShown } from "../lib/filesPrefs";
import { sortEntries, type Sort } from "../lib/sort";
import { useFilesPrefs } from "./useFilesPrefs";

// Parent columns are listed again each time the open folder changes; keeping the last answer per
// folder lets them draw at once instead of flashing empty while the fresh list arrives.
// shortcut: never evicted; one small entry list per folder visited in column view.
const cache = new Map<string, FileEntry[]>();

/** The visible items of `dir`, in `sort` order, for a parent column; `undefined` while loading. */
export function useColumnEntries(dir: string, sort: Sort): FileEntry[] | undefined {
  const prefs = useFilesPrefs();
  const [loaded, setLoaded] = useState<{ dir: string; entries: FileEntry[] } | null>(null);
  useEffect(() => {
    let live = true;
    filesApi.list(dir).then(
      (listing) => {
        cache.set(dir, listing.entries);
        if (live) setLoaded({ dir, entries: listing.entries });
      },
      () => live && setLoaded({ dir, entries: cache.get(dir) ?? [] }),
    );
    return () => {
      live = false;
    };
  }, [dir]);
  const raw = loaded?.dir === dir ? loaded.entries : cache.get(dir);
  return useMemo(
    () => raw && sortEntries(raw.filter((e) => isShown(e.name, prefs)), sort, prefs.foldersFirst),
    [raw, sort, prefs],
  );
}
