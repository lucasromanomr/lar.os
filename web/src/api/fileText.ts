// Reading and saving whole text files, for the Files text editor.
import { ApiError, request } from "./client";
import { downloadUrl, type FileEntry } from "./files";
import { spaceQuery, splitSpace, withSpace } from "./spaces";

/** Largest file the editor opens (the server refuses to save more). */
export const MAX_EDIT_BYTES = 5 * 1024 * 1024;

/** A whole text file and its `modified` when read, which the next save sends back. */
export type LoadedText = { text: string; modified: string | null };

/** Reads a whole file as UTF-8; anything that is not valid UTF-8 fails with `not_utf8_text`. */
export async function readWholeText(path: string): Promise<LoadedText> {
  const response = await fetch(downloadUrl(path, true), { cache: "no-store", credentials: "same-origin" });
  if (!response.ok) throw new ApiError(response.status, response.status === 404 ? "not_found" : "read_failed", "could not read the file");
  const modified = response.headers.get("x-lar-modified");
  try {
    return { text: new TextDecoder("utf-8", { fatal: true }).decode(await response.arrayBuffer()), modified };
  } catch {
    throw new ApiError(0, "not_utf8_text", "the file is not UTF-8 text");
  }
}

/** How a save treats the file on disk: only over the loaded version, always, or new only. */
export type SaveTextMode = { expected: string } | "overwrite" | "create";

/** Saves the editor's text; a file changed elsewhere fails with `changed_elsewhere`. */
export function saveText(path: string, text: string, mode: SaveTextMode): Promise<FileEntry> {
  const { space, path: rest } = splitSpace(path);
  const q = new URLSearchParams({ path: rest });
  if (mode === "overwrite") q.set("overwrite", "1");
  else if (mode !== "create") q.set("expected", mode.expected);
  return request<FileEntry>("PUT", `/v1/files/text?${q}${spaceQuery(space)}`, new Blob([text], { type: "text/plain" })).then((entry) =>
    withSpace(space, entry));
}
