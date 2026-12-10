import { Archive, Code, File, FileText, Film, Image, Music, Play, type IconComponent } from "@/design/icons";
import { type CSSProperties, type SyntheticEvent, useState } from "react";
import { cx, type Tone } from "@/design";
import { downloadUrl, thumbnailUrl, type FileEntry } from "@/api/files";
import { fileType, hasMediaThumbnail, isPdf, isPreviewable, type FileType } from "../lib/fileType";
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

/** SVGs are drawn by the browser itself, so small ones load as they are. */
const SVG_MAX_BYTES = 1024 * 1024;

/** Below this size the paper sheet is too small to read, so only the kind glyph is drawn. */
const SHEET_MIN_PX = 32;

function KindGlyph({ icon: Icon, small }: { icon: IconComponent; small: boolean }) {
  return small ? <Icon className={styles.plain} strokeWidth={1.8} /> : <DocumentGlyph icon={Icon} />;
}

export type FileIconProps = {
  entry: FileEntry;
  /** Edge in px: 64 in the icon grid, 20 in the list. */
  size: number;
  /** Show a server-drawn picture of a photo, video frame or PDF's first page. */
  thumbnail?: boolean;
};

/** Fades a thumbnail in once it has arrived instead of popping in half drawn. */
function showLoaded(event: SyntheticEvent<HTMLImageElement>) {
  event.currentTarget.dataset.loaded = "";
}

/** Where the picture of `entry` comes from, or null when it only gets its kind glyph. */
function thumbnailSource(entry: FileEntry): { src: string; page: boolean } | null {
  if (isPdf(entry)) return { src: thumbnailUrl(entry.path), page: true };
  if (hasMediaThumbnail(entry)) return { src: thumbnailUrl(entry.path), page: false };
  if (isPreviewable(entry) && entry.sizeBytes <= SVG_MAX_BYTES) return { src: downloadUrl(entry.path, true), page: false };
  return null;
}

/** The glyph of a file or folder, tinted by kind; photos, videos and PDFs can show a thumbnail. */
export function FileIcon({ entry, size, thumbnail }: FileIconProps) {
  const type = fileType(entry);
  const style = { "--size": `${size}px` } as CSSProperties;
  // The source that failed to load, so a new file (or a changed one) tries again.
  const [failed, setFailed] = useState<string | null>(null);
  const source = thumbnail ? thumbnailSource(entry) : null;
  if (source && source.src !== failed) {
    return (
      <span className={cx(styles.icon, styles.thumb, source.page && styles.page)} style={style} aria-hidden="true">
        <img src={source.src} alt="" loading="lazy" decoding="async" draggable={false} onLoad={showLoaded} onError={() => setFailed(source.src)} />
        {type === "video" && size >= SHEET_MIN_PX && <Play className={styles.play} aria-hidden="true" />}
      </span>
    );
  }
  return (
    <span className={styles.icon} data-type={type} data-tone={TONES[type]} style={style} aria-hidden="true">
      {type === "folder" ? <FolderGlyph /> : <KindGlyph icon={GLYPHS[type]} small={size < SHEET_MIN_PX} />}
    </span>
  );
}
