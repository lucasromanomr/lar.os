// The folder list edited in the "Folders…" dialog: pure, so the rules are tested on their own.
import type { SharedFolderRequest } from "@/api/generated/SharedFolderRequest";

/** The members' home folders live here; sharing one would hand a member another's files. */
const HOMES = "Users";

/** The child folders the picker offers: all but the members' home folders at the root. */
export function browsable(childPaths: readonly string[]): string[] {
  return childPaths.filter((path) => path !== HOMES);
}

/** Whether the folder open in the picker can be added: not the whole root, not chosen yet. */
export function canShare(at: string, chosen: readonly SharedFolderRequest[]): boolean {
  return at !== "" && !chosen.some((f) => f.path === at);
}

/** The folder above `path` ("" for the root). */
export function parentOf(path: string): string {
  return path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
}

/** Adds `path` read only, the safer start; adding it twice changes nothing. */
export function addFolder(list: readonly SharedFolderRequest[], path: string): SharedFolderRequest[] {
  return list.some((f) => f.path === path) ? [...list] : [...list, { path, writable: false }];
}

/** Drops `path` from the list. */
export function removeFolder(list: readonly SharedFolderRequest[], path: string): SharedFolderRequest[] {
  return list.filter((f) => f.path !== path);
}

/** Switches `path` between read only and read & write. */
export function setWritable(list: readonly SharedFolderRequest[], path: string, writable: boolean): SharedFolderRequest[] {
  return list.map((f) => (f.path === path ? { ...f, writable } : f));
}
