import { cx } from "@/design";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { FileIcon } from "../FileIcon";
import styles from "./Viewer.module.css";

export type PlaylistProps = { videos: FileEntry[]; index: number; onIndex: (index: number) => void };

/** "Up next": every video of the folder with its thumbnail; the playing one is marked. */
export function Playlist({ videos, index, onIndex }: PlaylistProps) {
  return (
    <nav className={styles.playlist} aria-label={t("files.video.playlist")}>
      <h2 className={styles.playlistTitle}>{t("files.video.playlist")}</h2>
      <ol>
        {videos.map((video, i) => (
          <li key={video.path}>
            <button type="button" className={cx(styles.track, i === index && styles.current, "sq")} aria-current={i === index || undefined} onClick={() => onIndex(i)}>
              <FileIcon entry={video} size={56} thumbnail />
              <span className="truncate">{video.name}</span>
            </button>
          </li>
        ))}
      </ol>
    </nav>
  );
}
