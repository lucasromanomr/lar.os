import type { FileEntry } from "@/api/files";
import { fileType } from "./fileType";

export const SORT_KEYS = ["name", "modified", "size", "type"] as const;
export type SortKey = (typeof SORT_KEYS)[number];
export type Sort = { key: SortKey; ascending: boolean };

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

function compare(a: FileEntry, b: FileEntry, key: SortKey): number {
  switch (key) {
    case "modified":
      return a.modified.localeCompare(b.modified);
    case "size":
      return a.sizeBytes - b.sizeBytes;
    case "type":
      return fileType(a).localeCompare(fileType(b));
    case "name":
      return 0;
  }
}

/** Folders first (unless `foldersFirst` is off); then by `key` (name breaks ties), in the chosen direction. */
export function sortEntries(entries: readonly FileEntry[], sort: Sort, foldersFirst = true): FileEntry[] {
  const sign = sort.ascending ? 1 : -1;
  return [...entries].sort((a, b) => {
    const folders = foldersFirst ? Number(b.kind === "dir") - Number(a.kind === "dir") : 0;
    if (folders !== 0) return folders;
    return sign * (compare(a, b, sort.key) || collator.compare(a.name, b.name));
  });
}

/** Clicking a column: same column flips the direction, another one starts ascending. */
export function nextSort(current: Sort | null, key: SortKey): Sort {
  return current?.key === key ? { key, ascending: !current.ascending } : { key, ascending: true };
}

export type LocationSort = { location: string; sort: Sort };
const MAX_SORTS = 100;

/** Most recently changed first. Locations are data, even if a folder is named "__proto__". */
export function withSort(sorts: readonly LocationSort[], location: string, sort: Sort | null): LocationSort[] {
  const others = sorts.filter((saved) => saved.location !== location);
  return sort ? [{ location, sort }, ...others].slice(0, MAX_SORTS) : others;
}

/** Read only complete overrides, ignoring corrupted entries and excess data. */
export function parseSorts(raw: unknown): LocationSort[] {
  if (!Array.isArray(raw)) return [];
  const sorts: LocationSort[] = [];
  for (const item of raw.slice(0, MAX_SORTS)) {
    if (typeof item?.location !== "string" || !SORT_KEYS.includes(item.sort?.key) || typeof item.sort.ascending !== "boolean") continue;
    sorts.push({ location: item.location, sort: { key: item.sort.key, ascending: item.sort.ascending } });
  }
  return sorts;
}
