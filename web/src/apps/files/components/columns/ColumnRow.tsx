import type { ButtonHTMLAttributes } from "react";
import type { FileEntry } from "@/api/files";
import { ChevronRight } from "@/design/icons";
import { FileIcon } from "../FileIcon";
import { ShareBadge } from "../ShareBadge";
import { TagDots } from "../TagDots";
import styles from "./Columns.module.css";

export type ColumnRowProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  entry: FileEntry;
  /** On the way to the open folder: tinted, as Finder draws the parent columns. */
  onPath?: boolean;
};

/** One item in a column: icon, name, tags and an arrow for folders. */
export function ColumnRow({ entry, onPath, ...button }: ColumnRowProps) {
  return (
    <button type="button" className={styles.row} data-on-path={onPath || undefined} {...button}>
      <FileIcon entry={entry} size={18} />
      <span className={`${styles.name} truncate`}>{entry.name}</span>
      <ShareBadge path={entry.path} placement="inline" />
      <TagDots path={entry.path} />
      {entry.kind === "dir" && <ChevronRight className={styles.arrow} aria-hidden="true" />}
    </button>
  );
}
