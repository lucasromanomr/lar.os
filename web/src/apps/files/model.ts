// Pure logic of the Files app: places, history, sorting, filtering and file kinds.

import type { FileEntry } from "../../api/contracts";

export type Location = { kind: "dir"; path: string } | { kind: "trash" };
export type SortKey = "name" | "modified" | "size" | "kind";
export type Sort = { key: SortKey; descending: boolean };
export type ViewMode = "icons" | "list";

/** What a file looks like and how it opens, from its extension. */
export type FileKind =
  | "folder"
  | "image"
  | "video"
  | "audio"
  | "pdf"
  | "archive"
  | "disk"
  | "sheet"
  | "code"
  | "text"
  | "file";

/** Favourite folders: well-known names under the files root. */
export const PLACES = [
  { id: "home", path: "" },
  { id: "documents", path: "Documents" },
  { id: "downloads", path: "Downloads" },
  { id: "media", path: "Media" },
] as const;

export type History = { stack: Location[]; index: number };

export const sameLocation = (a: Location, b: Location) =>
  a.kind === b.kind && (a.kind === "trash" || (b.kind === "dir" && a.path === b.path));

export function historyStart(location: Location): History {
  return { stack: [location], index: 0 };
}

export function current(history: History): Location {
  return history.stack[history.index] ?? { kind: "dir", path: "" };
}

/** Goes somewhere new: drops the forward entries, ignores going where we already are. */
export function navigate(history: History, location: Location): History {
  if (sameLocation(current(history), location)) return history;
  const stack = [...history.stack.slice(0, history.index + 1), location];
  return { stack, index: stack.length - 1 };
}

export const canGoBack = (h: History) => h.index > 0;
export const canGoForward = (h: History) => h.index < h.stack.length - 1;
export const goBack = (h: History): History => (canGoBack(h) ? { ...h, index: h.index - 1 } : h);
export const goForward = (h: History): History => (canGoForward(h) ? { ...h, index: h.index + 1 } : h);

export function parentPath(path: string): string | null {
  if (path === "") return null;
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
}

export function baseName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

export function joinPath(dir: string, name: string): string {
  return dir ? `${dir}/${name}` : name;
}

/** Each ancestor of `path`, root first: "a/b" → ["", "a", "a/b"]. */
export function crumbs(path: string): string[] {
  if (path === "") return [""];
  const parts = path.split("/");
  return ["", ...parts.map((_, i) => parts.slice(0, i + 1).join("/"))];
}

const EXT: Record<string, FileKind> = {};
const add = (kind: FileKind, list: string) => list.split(" ").forEach((e) => (EXT[e] = kind));
add("image", "jpg jpeg png gif webp heic heif avif bmp tif tiff svg raw dng");
add("video", "mp4 mkv mov avi webm m4v wmv flv");
add("audio", "mp3 flac wav aac m4a ogg opus wma");
add("pdf", "pdf");
add("archive", "zip tar gz tgz zst xz bz2 7z rar deb");
add("disk", "iso img dmg qcow2 vmdk");
add("sheet", "xlsx xls csv ods numbers");
add("code", "js ts tsx jsx rs py go sh yml yaml json toml html css c h cpp java rb php sql");
add("text", "txt md rtf doc docx odt pages log conf ini");

export function extension(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
}

export function fileKind(entry: Pick<FileEntry, "name" | "kind">): FileKind {
  if (entry.kind === "dir") return "folder";
  return EXT[extension(entry.name)] ?? "file";
}

/** Opens in a browser tab instead of downloading. */
export function previewable(kind: FileKind): boolean {
  return kind === "image" || kind === "video" || kind === "audio" || kind === "pdf";
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

/** Folders first, then by the chosen column; ties fall back to the name. */
export function sortEntries(entries: readonly FileEntry[], sort: Sort): FileEntry[] {
  const dir = sort.descending ? -1 : 1;
  const byName = (a: FileEntry, b: FileEntry) => collator.compare(a.name, b.name);
  const compare: Record<SortKey, (a: FileEntry, b: FileEntry) => number> = {
    name: byName,
    modified: (a, b) => Date.parse(a.modified) - Date.parse(b.modified),
    size: (a, b) => a.sizeBytes - b.sizeBytes,
    kind: (a, b) => collator.compare(fileKind(a), fileKind(b)) || collator.compare(extension(a.name), extension(b.name)),
  };
  return [...entries].sort((a, b) => {
    const folders = (a.kind === "dir" ? 0 : 1) - (b.kind === "dir" ? 0 : 1);
    return folders || dir * compare[sort.key](a, b) || byName(a, b);
  });
}

/** Case- and accent-insensitive match on the name. */
export function matches(name: string, query: string): boolean {
  const norm = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const q = norm(query.trim());
  return q === "" || norm(name).includes(q);
}

/** A free name for a new item: "name", then "name 2", "name 3"... */
export function uniqueName(base: string, taken: ReadonlySet<string>): string {
  if (!taken.has(base)) return base;
  for (let n = 2; ; n++) {
    const candidate = `${base} ${n}`;
    if (!taken.has(candidate)) return candidate;
  }
}

/** Items between two indexes (inclusive), for shift-click selection. */
export function rangeOf<T>(items: readonly T[], a: number, b: number): T[] {
  const [from, to] = a <= b ? [a, b] : [b, a];
  return items.slice(Math.max(0, from), to + 1);
}
