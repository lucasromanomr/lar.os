import type { CSSProperties } from "react";
import { ContextMenuArea, cx } from "@/design";
import { useFilesPrefs } from "../hooks/useFilesPrefs";
import { FileIcon } from "./FileIcon";
import { ShareBadge } from "./ShareBadge";
import { TagDots } from "./TagDots";
import { entryItems } from "./entryMenu";
import { pressProps, type EntriesViewProps } from "./entryPress";
import styles from "./IconGrid.module.css";

/** Finder's icon view: big icons (or image thumbnails) with the name under them. */
export function IconGrid(props: EntriesViewProps) {
  const { entries, selected, handlers } = props;
  const { thumbnails } = useFilesPrefs();
  return (
    <ul className={styles.grid}>
      {entries.map((entry, index) => (
        <li key={entry.path} className="enter-stagger" style={{ "--i": index } as CSSProperties}>
          <ContextMenuArea items={entryItems(entry, selected, handlers)}>
            <button type="button" className={cx(styles.tile, "sq")} {...pressProps(entry, props)}>
              <span className={styles.iconBox}>
                <FileIcon entry={entry} size={64} thumbnail={thumbnails} />
                <ShareBadge path={entry.path} placement="overlay" />
              </span>
              <span className={styles.name}>{entry.name}</span>
              <TagDots path={entry.path} />
            </button>
          </ContextMenuArea>
        </li>
      ))}
    </ul>
  );
}
