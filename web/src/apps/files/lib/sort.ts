import type { FileEntry } from "@/api/files";
import { fileType } from "./fileType";

export type SortKey = "name" | "modified" | "size" | "type";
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
export function nextSort(current: Sort, key: SortKey): Sort {
  return current.key === key ? { key, ascending: !current.ascending } : { key, ascending: true };
}
