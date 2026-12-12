import { useEffect, useMemo, useState } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { currentUsername } from "@/auth/currentUser";
import { isShown } from "../lib/filesPrefs";
import { sortEntries } from "../lib/sort";
import { useFilesPrefs } from "./useFilesPrefs";

// Parent columns are listed again each time the open folder changes; keeping the last answer per
// folder lets them draw at once instead of flashing empty while the fresh list arrives.
// shortcut: never evicted; one small entry list per folder visited in column view.
const cache = new Map<string, FileEntry[]>();

/** The visible items of `dir`, in its own order, for a parent column; `undefined` while loading. */
export function useColumnEntries(dir: string): FileEntry[] | undefined {
  const prefs = useFilesPrefs();
  const sort = prefs.sorts.find((item) => item.location === dir)?.sort ?? prefs.sort;
  const key = `${currentUsername() ?? ""}\0${dir}`;
  const [loaded, setLoaded] = useState<{ key: string; entries: FileEntry[] } | null>(null);
  useEffect(() => {
    let live = true;
    filesApi.list(dir).then(
      (listing) => {
        cache.set(key, listing.entries);
        if (live) setLoaded({ key, entries: listing.entries });
      },
      () => live && setLoaded({ key, entries: cache.get(key) ?? [] }),
    );
    return () => {
      live = false;
    };
  }, [dir, key]);
  const raw = loaded?.key === key ? loaded.entries : cache.get(key);
  return useMemo(
    () => raw && sortEntries(raw.filter((e) => isShown(e.name, prefs)), sort, prefs.foldersFirst),
    [raw, sort, prefs],
  );
}
