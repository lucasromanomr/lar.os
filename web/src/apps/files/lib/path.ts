// Pure helpers for the `/`-separated paths the files API speaks (relative to the files root).
import { splitSpace } from "@/api/spaces";

export type Crumb = { name: string; path: string };

export function joinPath(dir: string, name: string): string {
  return dir ? `${dir}/${name}` : name;
}

/** Parent folder of `path`; the root ("") is its own parent. */
export function parentPath(path: string): string {
  const cut = path.lastIndexOf("/");
  return cut < 0 ? "" : path.slice(0, cut);
}

export function baseName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** Every folder from the root down to `path`, the root first with an empty name. */
export function crumbs(path: string): Crumb[] {
  // A shared folder is a place of its own: its crumbs start at the folder, not at Home.
  const list: Crumb[] = splitSpace(path).space === null ? [{ name: "", path: "" }] : [];
  if (!path) return list;
  let current = "";
  for (const name of path.split("/")) {
    current = joinPath(current, name);
    list.push({ name, path: current });
  }
  return list;
}

/** Lower-case extension without the dot; "" for none and for dot files like ".env". */
export function extension(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot <= 0 ? "" : name.slice(dot + 1).toLowerCase();
}

/** Length of the part of `name` before its extension, to preselect it when renaming. */
export function stemLength(name: string): number {
  const ext = extension(name);
  return ext ? name.length - ext.length - 1 : name.length;
}

export type NameProblem = "empty" | "slash" | "dots" | "long";

/** Same rules the server applies to a single name (docs/features/files.md). */
export function nameProblem(name: string): NameProblem | null {
  if (name.trim() === "") return "empty";
  if (name.includes("/") || name.includes("\0")) return "slash";
  if (name === "." || name === "..") return "dots";
  if (new TextEncoder().encode(name).length > 255) return "long";
  return null;
}
