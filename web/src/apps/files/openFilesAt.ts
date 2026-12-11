// Opening Files at a folder from outside the app, for the global search.
import { requestChannel } from "@/lib/requestChannel";
import { requestOpenApp } from "../openRequests";

/** Folders (relative to the files root) asked for from outside Files. */
export const filesRequests = requestChannel<string>();

/** The folder that holds `path`: `""` (the root) for an item at the top. */
export function parentOf(path: string): string {
  const cut = path.lastIndexOf("/");
  return cut < 0 ? "" : path.slice(0, cut);
}

/** Opens the Files window at folder `path`. */
export function openFilesAt(path: string): void {
  filesRequests.send(path);
  requestOpenApp("files");
}
