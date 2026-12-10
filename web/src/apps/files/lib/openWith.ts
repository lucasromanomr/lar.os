import type { FileEntry, FileIdentity } from "@/api/files";
import type { MessageKey } from "@/i18n";
import { fileType } from "./fileType";
import { extension } from "./path";

/** Ways Files can show a file inside the app. */
export type Viewer = "image" | "video" | "audio" | "text" | "pdf";

/** Images the browser draws by itself (the server may add HEIC and others as thumbnails only). */
const BROWSER_IMAGES = new Set(["image/jpeg", "image/png", "image/gif", "image/webp", "image/avif", "image/bmp", "image/svg+xml"]);

/** Viewers that fit what the file really holds, best first. */
export function viewersFor(identity: Pick<FileIdentity, "kind" | "mime">): Viewer[] {
  switch (identity.kind) {
    case "image":
      return BROWSER_IMAGES.has(identity.mime) ? ["image"] : [];
    case "video":
      return ["video"];
    case "audio":
      return ["audio"];
    case "text":
      return ["text"];
    case "document":
      return identity.mime === "application/pdf" ? ["pdf"] : [];
    default:
      return [];
  }
}

/** Sentence describing the kind of content, for the sheet. */
export function kindKey(kind: string): MessageKey {
  const known = ["image", "video", "audio", "archive", "document", "font", "application", "text"];
  return (known.includes(kind) ? `files.openWith.kind.${kind}` : "files.openWith.kind.unknown") as MessageKey;
}

/** The content's usual extension when the name says something else ("scan" that is a PNG). */
export function mismatchedExtension(entry: Pick<FileEntry, "name">, identity: Pick<FileIdentity, "extension" | "kind">): string | null {
  if (!identity.extension || identity.kind === "text") return null;
  return extension(entry.name) === identity.extension ? null : identity.extension;
}

/** Files that open straight in the text viewer by their name (notes, code, configs). */
export function opensAsText(entry: Pick<FileEntry, "kind" | "name">): boolean {
  return fileType(entry) === "code" || ["txt", "md", "csv", "log"].includes(extension(entry.name));
}
