// Folders shared with a member live in their own "space" on the server (`?space=<id>`,
// docs/features/shared-folders.md). In the web app such a folder is written as a path
// whose first segment is `::<id>`, so every screen keeps passing plain strings; only this
// module and the files API wrappers know about it.

/** First segment of a path inside a shared folder. */
const MARK = "::";

/** The web path of the shared folder `id` itself. */
export function spaceRoot(id: number): string {
  return `${MARK}${id}`;
}

/** A path split into the shared folder it is in (`null` = the member's own files) and the rest. */
export type SpacePath = { space: number | null; path: string };

/** Splits a web path; paths outside any shared folder come back unchanged. */
export function splitSpace(path: string): SpacePath {
  if (!path.startsWith(MARK)) return { space: null, path };
  const cut = path.indexOf("/");
  const head = cut < 0 ? path : path.slice(0, cut);
  const id = Number(head.slice(MARK.length));
  if (!Number.isInteger(id) || id <= 0) return { space: null, path };
  return { space: id, path: cut < 0 ? "" : path.slice(cut + 1) };
}

/** The web path of `path` (as the server names it) inside `space`. */
export function joinSpace(space: number | null, path: string): string {
  if (space === null) return path;
  return path ? `${spaceRoot(space)}/${path}` : spaceRoot(space);
}

/** `&space=<id>` for a query string, or nothing. */
export function spaceQuery(space: number | null): string {
  return space === null ? "" : `&space=${space}`;
}

/** Whether `name` is the first segment of a shared folder's path (for breadcrumbs). */
export function isSpaceSegment(name: string): boolean {
  return splitSpace(name).space !== null && !name.includes("/");
}

/** Both paths in the same space, or `null` when an action would cross spaces. */
export function sameSpace(paths: readonly string[]): { space: number | null; paths: string[] } | null {
  const split = paths.map(splitSpace);
  const space = split[0]?.space ?? null;
  if (split.some((s) => s.space !== space)) return null;
  return { space, paths: split.map((s) => s.path) };
}

const names = new Map<number, string>();
const readOnly = new Set<number>();

/** Remembers the shared folders' names (for titles and breadcrumbs) and which are read only. */
export function setSpaceNames(list: readonly { id: number; name: string; writable?: boolean }[]): void {
  names.clear();
  readOnly.clear();
  for (const item of list) {
    names.set(item.id, item.name);
    if (item.writable === false) readOnly.add(item.id);
  }
}

/** Whether `path` lies in a folder shared read only: the server refuses every change there. */
export function isReadOnlyPath(path: string): boolean {
  const { space } = splitSpace(path);
  return space !== null && readOnly.has(space);
}

/** The name of a shared folder, or its marker when unknown. */
export function spaceName(id: number): string {
  return names.get(id) ?? spaceRoot(id);
}

/** Puts `space` back in front of every path an answer carries. */
export function withSpace<T>(space: number | null, value: T): T {
  if (space === null) return value;
  return mapPaths(value, space) as T;
}

function mapPaths(value: unknown, space: number): unknown {
  if (Array.isArray(value)) return value.map((v) => mapPaths(v, space));
  if (value === null || typeof value !== "object") return value;
  const out: Record<string, unknown> = {};
  for (const [key, v] of Object.entries(value)) {
    out[key] = (key === "path" || key === "originalPath") && typeof v === "string" ? joinSpace(space, v) : mapPaths(v, space);
  }
  return out;
}
