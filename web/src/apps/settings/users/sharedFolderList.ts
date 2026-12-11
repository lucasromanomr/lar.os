// The folder list edited in the "Folders…" dialog: pure, so the rules are tested on their own.
import type { SharedFolderRequest } from "@/api/generated/SharedFolderRequest";

/** The members' home folders live here; sharing one would hand a member another's files. */
const HOMES = "Users";

/** Folders of the root that can still be shared: not chosen yet and not the home folders. */
export function candidates(rootFolders: readonly string[], chosen: readonly SharedFolderRequest[]): string[] {
  const taken = new Set(chosen.map((f) => f.path));
  return rootFolders.filter((name) => name !== HOMES && !taken.has(name));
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
