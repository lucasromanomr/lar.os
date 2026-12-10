// Reading the start of a file as text, for the Files text viewer.
import { ApiError } from "./client";
import { downloadUrl } from "./files";

/** Biggest piece of a file the text viewer reads. */
export const TEXT_PREVIEW_BYTES = 512 * 1024;

/** The start of a file decoded as UTF-8, and whether the file goes on past it. */
export async function readTextStart(path: string, maxBytes = TEXT_PREVIEW_BYTES): Promise<{ text: string; truncated: boolean }> {
  const response = await fetch(downloadUrl(path, true), { headers: { Range: `bytes=0-${maxBytes - 1}` }, credentials: "same-origin" });
  if (!response.ok) throw new ApiError(response.status, response.status === 404 ? "not_found" : "read_failed", "could not read the file");
  const total = Number(response.headers.get("content-range")?.split("/")[1] ?? Number.NaN);
  // A cut in the middle of a character shows as one replacement sign at the end; fine for a preview.
  const text = new TextDecoder().decode(await response.arrayBuffer());
  return { text, truncated: response.status === 206 && total > maxBytes };
}
