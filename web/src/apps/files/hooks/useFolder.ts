import { useMemo, useState } from "react";
import { filesApi, type FileEntry } from "@/api/files";
import { isShown } from "../lib/filesPrefs";
import { DEFAULT_FILTERS, type SearchFilters } from "../lib/search";
import { sortEntries, type Sort } from "../lib/sort";
import { useDeepSearch } from "./useDeepSearch";
import type { TagColor } from "../lib/tags";
import { loadRecents } from "./useRecents";
import { useFilesPrefs } from "./useFilesPrefs";
import { useListing } from "./useListing";
import { useRevealScroll, type Reveal } from "./useReveal";
import { useSelection } from "./useSelection";

export type ViewMode = "icons" | "list" | "columns";

/** Items gathered from many folders instead of one: Recents, or everything of one tag colour. */
export type Collection = { kind: "recents" } | { kind: "tag"; color: TagColor };

function loader(path: string, collection: Collection | undefined): () => Promise<FileEntry[]> {
  if (collection?.kind === "recents") return loadRecents;
  if (collection?.kind === "tag") return () => filesApi.tagged("", collection.color).then((r) => r.entries);
  return () => filesApi.list(path).then((l) => l.entries);
}

/**
 * Everything one open folder needs: its items, the search, the sort and the selection.
 * `reveal` is an item the global search found here, to select and scroll to.
 */
export function useFolder(path: string, refreshKey: number, collection?: Collection, reveal?: Reveal) {
  const recents = collection?.kind === "recents";
  // The path is the listing's identity; `refreshKey` only reloads it, keeping the items on screen.
  // Recents is no folder: its files come from many, newest opened first.
  const key = collection ? `\0${collection.kind === "tag" ? `tag:${collection.color}` : "recents"}` : path;
  const listing = useListing<FileEntry>(key, loader(path, collection), refreshKey);
  const prefs = useFilesPrefs();
  // A choice made in this window wins; until then the defaults from Settings > Files apply.
  const [chosenView, setView] = useState<ViewMode | null>(null);
  const [chosenSort, setSort] = useState<Sort | null>(null);
  const view = chosenView ?? prefs.view;
  const sort = chosenSort ?? prefs.sort;
  const [search, setSearch] = useState({ path, query: "" });
  const query = search.path === path ? search.query : "";
  // The filters outlive a folder change, like Finder's search bar; the text does not.
  const [filters, setFilters] = useState<SearchFilters>(DEFAULT_FILTERS);
  // Recents is filtered in place; a search through subfolders makes no sense there.
  const deep = useDeepSearch(path, collection ? "" : query, filters);
  const selection = useSelection(path, reveal);

  const all = listing.items;
  const entries = useMemo(() => {
    const needle = query.trim().toLocaleLowerCase();
    // Subfolder results replace the folder once they arrive; until then the folder is filtered.
    const source = deep.active && deep.entries ? deep.entries : all;
    const visible = (source ?? []).filter((e) => isShown(e.name, prefs));
    if (deep.active && deep.entries) return sortEntries(visible, sort, prefs.foldersFirst);
    if (recents && !chosenSort && !needle) return visible;
    const shown = needle ? visible.filter((e) => e.name.toLocaleLowerCase().includes(needle)) : visible;
    return sortEntries(shown, sort, prefs.foldersFirst);
  }, [all, query, sort, prefs, deep.active, deep.entries, recents, chosenSort]);

  useRevealScroll(reveal, entries.length > 0);
  const selected = useMemo(() => entries.filter((e) => selection.paths.has(e.path)), [entries, selection.paths]);

  return {
    path,
    collection,
    listing,
    entries,
    total: all?.filter((e) => isShown(e.name, prefs)).length ?? 0,
    view,
    setView,
    sort,
    setSort,
    query,
    setQuery: (next: string) => setSearch({ path, query: next }),
    filters,
    setFilters,
    deep,
    selection,
    selected,
  };
}

export type Folder = ReturnType<typeof useFolder>;
