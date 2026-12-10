import type { FileEntry } from "@/api/files";
import { parentPath } from "./path";

/** Where a search looks: only the open folder (instant, no server) or every folder below it. */
export type SearchScope = "folder" | "subfolders";
export type SearchKind = "any" | "folder" | "image" | "video" | "audio" | "document" | "archive";
export type SearchSize = "any" | "10mb" | "100mb" | "1gb";
export type SearchDate = "any" | "1" | "7" | "30" | "365";

/** The choices of the search bar. */
export type SearchFilters = { scope: SearchScope; kind: SearchKind; size: SearchSize; date: SearchDate };

export const DEFAULT_FILTERS: SearchFilters = { scope: "subfolders", kind: "any", size: "any", date: "any" };

const MIN_BYTES: Record<Exclude<SearchSize, "any">, number> = { "10mb": 10 * 1024 ** 2, "100mb": 100 * 1024 ** 2, "1gb": 1024 ** 3 };

/** Whether the server should search: subfolders asked for and at least 2 characters typed. */
export function isDeepSearch(query: string, filters: SearchFilters): boolean {
  return filters.scope === "subfolders" && query.trim().length >= 2;
}

/** Query string for `GET /api/v1/files/search`. */
export function searchParams(path: string, query: string, filters: SearchFilters): string {
  const params = new URLSearchParams({ path, q: query.trim() });
  if (filters.kind !== "any") params.set("kind", filters.kind);
  if (filters.size !== "any") params.set("minBytes", String(MIN_BYTES[filters.size]));
  if (filters.date !== "any") params.set("withinDays", filters.date);
  return params.toString();
}

/** Whether any filter beyond the scope narrows the search (shown as a reset button). */
export function hasFilters(filters: SearchFilters): boolean {
  return filters.kind !== "any" || filters.size !== "any" || filters.date !== "any";
}

/** The folder a result sits in, relative to where the search started ("" when right there). */
export function resultFolder(entry: Pick<FileEntry, "path">, base: string): string {
  const parent = parentPath(entry.path);
  if (parent === base) return "";
  return base && parent.startsWith(`${base}/`) ? parent.slice(base.length + 1) : parent;
}
