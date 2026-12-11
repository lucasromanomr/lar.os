// Opening Files at a folder from outside the app, for the global search.
import { requestChannel } from "@/lib/requestChannel";
import { requestOpenApp } from "../openRequests";

/** A place asked for from outside Files: a folder, and optionally an item in it to select. */
export type FilesRequest = { dir: string; select?: string };

/** Places (relative to the files root) asked for from outside Files. */
export const filesRequests = requestChannel<FilesRequest>();

/** The folder that holds `path`: `""` (the root) for an item at the top. */
export function parentOf(path: string): string {
  const cut = path.lastIndexOf("/");
  return cut < 0 ? "" : path.slice(0, cut);
}

/** Opens the Files window at folder `dir`, selecting the item at `select` when given. */
export function openFilesAt(dir: string, select?: string): void {
  filesRequests.send(select === undefined ? { dir } : { dir, select });
  requestOpenApp("files");
}
