import type { FileEntry } from "@/api/files";
import { extension } from "./path";

export type FileType = "folder" | "image" | "video" | "audio" | "archive" | "document" | "code" | "other";

const BY_EXTENSION = new Map<string, FileType>();
const GROUPS: Record<Exclude<FileType, "folder" | "other">, string> = {
  image: "jpg jpeg png gif webp avif bmp svg heic tif tiff",
  video: "mp4 mkv mov avi webm m4v 3gp mts m2ts wmv flv mpg mpeg",
  audio: "mp3 flac wav ogg m4a aac opus",
  archive: "zip tar gz tgz bz2 xz 7z rar",
  document: "pdf doc docx odt rtf txt md xls xlsx ods csv ppt pptx odp pages numbers key",
  code: "json yaml yml toml xml html css js ts tsx rs py sh go c h cpp conf ini env",
};
for (const [type, list] of Object.entries(GROUPS)) {
  for (const ext of list.split(" ")) BY_EXTENSION.set(ext, type as FileType);
}

/** Images a browser shows by itself, so the preview can open them. */
const PREVIEWABLE = new Set(["jpg", "jpeg", "png", "gif", "webp", "avif", "bmp", "svg"]);

export function fileType(entry: Pick<FileEntry, "kind" | "name">): FileType {
  if (entry.kind === "dir") return "folder";
  return BY_EXTENSION.get(extension(entry.name)) ?? "other";
}

export function isPreviewable(entry: Pick<FileEntry, "kind" | "name">): boolean {
  return entry.kind !== "dir" && PREVIEWABLE.has(extension(entry.name));
}

/** Audio the shell player can stream (whether the browser decodes it is checked on play). */
export function isAudio(entry: Pick<FileEntry, "kind" | "name">): boolean {
  return fileType(entry) === "audio";
}

/** PDFs, whose first page the server can draw as a thumbnail. */
export function isPdf(entry: Pick<FileEntry, "kind" | "name">): boolean {
  return entry.kind !== "dir" && extension(entry.name) === "pdf";
}

/** Pictures and videos the server draws a JPEG thumbnail of (ffmpeg); mirrors `ThumbnailSource`. */
const SERVER_THUMBNAILS = new Set([
  "avif", "bmp", "gif", "heic", "heif", "jpeg", "jpg", "png", "tif", "tiff", "webp",
  "3gp", "avi", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts", "webm", "wmv",
]);

export function hasMediaThumbnail(entry: Pick<FileEntry, "kind" | "name">): boolean {
  return entry.kind !== "dir" && SERVER_THUMBNAILS.has(extension(entry.name));
}

/** Videos: opened in the Files video player with the other videos of the folder. */
export function isVideo(entry: Pick<FileEntry, "kind" | "name">): boolean {
  return fileType(entry) === "video";
}
