import { ChevronLeft, ChevronRight, Download, X } from "@/design/icons";
import { Dialog } from "radix-ui";
import { useState, type KeyboardEvent } from "react";
import { Button, IconButton } from "@/design";
import { downloadUrl, type FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { Playlist } from "./Playlist";
import styles from "./Viewer.module.css";

export type VideoPlayerProps = {
  /** The videos of the folder, in the order shown, and the one playing. */
  videos: FileEntry[];
  index: number;
  onIndex: (index: number) => void;
  onClose: () => void;
  onDownload: (entry: FileEntry) => void;
};

/**
 * Full-window video player with the folder's other videos beside it (below on phones).
 * Plays the file itself with HTTP ranges, so seeking works; the next video starts when one ends.
 */
export function VideoPlayer({ videos, index, onIndex, onClose, onDownload }: VideoPlayerProps) {
  const video = videos[index];
  // The path that failed to play, so switching to another video clears the message.
  const [failed, setFailed] = useState<string | null>(null);
  if (!video) return null;
  const hasPrev = index > 0;
  const hasNext = index < videos.length - 1;
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.target instanceof HTMLVideoElement) return; // the player's own keys (seek, volume)
    if (event.key === "ArrowLeft" && hasPrev) onIndex(index - 1);
    if (event.key === "ArrowRight" && hasNext) onIndex(index + 1);
  };

  return (
    <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className={styles.overlay} />
        <Dialog.Content className={styles.content} onKeyDown={onKeyDown} aria-describedby={undefined}>
          <header className={styles.bar}>
            <IconButton label={t("files.preview.close")} onClick={onClose}>
              <X aria-hidden="true" />
            </IconButton>
            <div className={styles.titles}>
              <Dialog.Title className={`${styles.title} truncate`}>{video.name}</Dialog.Title>
              <p className={styles.position}>{t("files.preview.position", { n: index + 1, total: videos.length })}</p>
            </div>
            <IconButton label={t("files.download")} onClick={() => onDownload(video)}>
              <Download aria-hidden="true" />
            </IconButton>
          </header>
          <div className={styles.player}>
            <div className={styles.stage}>
              {failed === video.path ? (
                <div className={styles.unplayable} role="alert">
                  <p>{t("files.video.unplayable")}</p>
                  <Button onClick={() => onDownload(video)}>{t("files.download")}</Button>
                </div>
              ) : (
                // oxlint-disable-next-line jsx-a11y/media-has-caption -- personal videos have no caption files
                <video key={video.path} className={styles.image} src={downloadUrl(video.path, true)} controls autoPlay playsInline
                  onError={() => setFailed(video.path)} onEnded={() => hasNext && onIndex(index + 1)} />
              )}
              {hasPrev && (
                <IconButton className={styles.prev} label={t("files.video.previous")} size="lg" onClick={() => onIndex(index - 1)}>
                  <ChevronLeft aria-hidden="true" />
                </IconButton>
              )}
              {hasNext && (
                <IconButton className={styles.next} label={t("files.video.next")} size="lg" onClick={() => onIndex(index + 1)}>
                  <ChevronRight aria-hidden="true" />
                </IconButton>
              )}
            </div>
            {videos.length > 1 && <Playlist videos={videos} index={index} onIndex={onIndex} />}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
