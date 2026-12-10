import { useMemo, useState } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { sortEntries, type Sort } from "../lib/sort";
import { useListing } from "./useListing";
import { useSelection } from "./useSelection";

export type ViewMode = "icons" | "list";

/** Everything one open folder needs: its items, the search, the sort and the selection. */
export function useFolder(path: string, refreshKey: number) {
  // The path is the listing's identity; `refreshKey` only reloads it, keeping the items on screen.
  const listing = useListing<FileEntry>(path, () => filesApi.list(path).then((l) => l.entries), refreshKey);
  const [view, setView] = useState<ViewMode>("icons");
  const [sort, setSort] = useState<Sort>({ key: "name", ascending: true });
  const [search, setSearch] = useState({ path, query: "" });
  const query = search.path === path ? search.query : "";
  const selection = useSelection(path);

  const all = listing.items;
  const entries = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    const shown = needle ? (all ?? []).filter((e) => e.name.toLocaleLowerCase().includes(needle)) : (all ?? []);
    return sortEntries(shown, sort);
  }, [all, query, sort]);

  const selected = useMemo(() => entries.filter((e) => selection.paths.has(e.path)), [entries, selection.paths]);

  return {
    listing,
    entries,
    total: all?.length ?? 0,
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
