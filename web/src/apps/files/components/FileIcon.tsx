import { Archive, Code, File, FileText, Film, Image, Music, type IconComponent } from "@/design/icons";
import type { CSSProperties } from "react";
import { cx, type Tone } from "@/design";
import { downloadUrl, type FileEntry } from "@/api/files";
import { fileType, isPreviewable, type FileType } from "../lib/fileType";
import { DocumentGlyph, FolderGlyph } from "./glyphs";
import styles from "./FileIcon.module.css";

const TONES: Record<FileType, Tone> = {
  folder: "cyan",
  image: "purple",
  video: "pink",
  audio: "red",
  archive: "orange",
  document: "blue",
  code: "green",
  other: "graphite",
};

const GLYPHS: Record<Exclude<FileType, "folder">, IconComponent> = {
  image: Image,
  video: Film,
  audio: Music,
  archive: Archive,
  document: FileText,
  code: Code,
  other: File,
};

// shortcut: thumbnails load the original image; skip big ones until the server makes thumbnails.
const THUMBNAIL_MAX_BYTES = 8 * 1024 * 1024;

/** Below this size the paper sheet is too small to read, so only the kind glyph is drawn. */
const SHEET_MIN_PX = 32;

function KindGlyph({ icon: Icon, small }: { icon: IconComponent; small: boolean }) {
  return small ? <Icon className={styles.plain} strokeWidth={1.8} /> : <DocumentGlyph icon={Icon} />;
}

export type FileIconProps = {
  entry: FileEntry;
  /** Edge in px: 64 in the icon grid, 20 in the list. */
  size: number;
  /** Show a picture of the image itself when cheap enough. */
  thumbnail?: boolean;
};

/** The glyph of a file or folder, tinted by kind; images can show a thumbnail. */
export function FileIcon({ entry, size, thumbnail }: FileIconProps) {
  const type = fileType(entry);
  const style = { "--size": `${size}px` } as CSSProperties;
  if (thumbnail && isPreviewable(entry) && entry.sizeBytes <= THUMBNAIL_MAX_BYTES) {
    return (
      <span className={cx(styles.icon, styles.thumb)} style={style} aria-hidden="true">
        <img src={downloadUrl(entry.path, true)} alt="" loading="lazy" decoding="async" draggable={false} />
      </span>
    );
  }
  return (
    <span className={styles.icon} data-type={type} data-tone={TONES[type]} style={style} aria-hidden="true">
      {type === "folder" ? <FolderGlyph /> : <KindGlyph icon={GLYPHS[type]} small={size < SHEET_MIN_PX} />}
    </span>
  );
}
