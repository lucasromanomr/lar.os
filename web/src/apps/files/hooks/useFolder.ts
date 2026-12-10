import { useMemo, useState } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { isShown } from "../lib/filesPrefs";
import { sortEntries, type Sort } from "../lib/sort";
import { useFilesPrefs } from "./useFilesPrefs";
import { useListing } from "./useListing";
import { useSelection } from "./useSelection";

export type ViewMode = "icons" | "list";

/** Everything one open folder needs: its items, the search, the sort and the selection. */
export function useFolder(path: string, refreshKey: number) {
  // The path is the listing's identity; `refreshKey` only reloads it, keeping the items on screen.
  const listing = useListing<FileEntry>(path, () => filesApi.list(path).then((l) => l.entries), refreshKey);
  const prefs = useFilesPrefs();
  // A choice made in this window wins; until then the defaults from Settings > Files apply.
  const [chosenView, setView] = useState<ViewMode | null>(null);
  const [chosenSort, setSort] = useState<Sort | null>(null);
  const view = chosenView ?? prefs.view;
  const sort = chosenSort ?? prefs.sort;
  const [search, setSearch] = useState({ path, query: "" });
  const query = search.path === path ? search.query : "";
  const selection = useSelection(path);

  const all = listing.items;
  const entries = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    const visible = (all ?? []).filter((e) => isShown(e.name, prefs));
    const shown = needle ? visible.filter((e) => e.name.toLocaleLowerCase().includes(needle)) : visible;
    return sortEntries(shown, sort, prefs.foldersFirst);
  }, [all, query, sort, prefs]);

  const selected = useMemo(() => entries.filter((e) => selection.paths.has(e.path)), [entries, selection.paths]);

  return {
    listing,
    entries,
    total: all?.filter((e) => isShown(e.name, prefs)).length ?? 0,
    view,
    setView,
    sort,
    setSort,
    query,
    setQuery: (next: string) => setSearch({ path, query: next }),
    selection,
    selected,
  };
}

export type Folder = ReturnType<typeof useFolder>;
