import { ChevronLeft, ChevronRight, Download, X } from "@/design/icons";
import { Dialog } from "radix-ui";
import { useRef } from "react";
import { IconButton } from "@/design";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { useFilesPrefs } from "../../hooks/useFilesPrefs";
import { usePlayerKeys } from "../../hooks/usePlayerKeys";
import type { StageControls } from "../../hooks/useStageControls";
import { Playlist } from "./Playlist";
import { VideoStage } from "./VideoStage";
import { focusContent } from "./focusContent";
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
 * The next video starts when one ends; `VideoStage` falls back to the server's conversion.
 * Keyboard shortcuts follow Settings > Files (see `playerKeys.ts`).
 */
export function VideoPlayer({ videos, index, onIndex, onClose, onDownload }: VideoPlayerProps) {
  const prefs = useFilesPrefs();
  const stage = useRef<StageControls>(null);
  const step = (delta: -1 | 1) => {
    const next = index + delta;
    if (next >= 0 && next < videos.length) onIndex(next);
  };
  const { onKeyDown, rate, osd } = usePlayerKeys({ prefs, stage, step });
  const video = videos[index];
  if (!video) return null;
  const hasPrev = index > 0;
  const hasNext = index < videos.length - 1;

  return (
    <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className={styles.overlay} />
        <Dialog.Content className={styles.content} onKeyDown={onKeyDown} onOpenAutoFocus={focusContent} aria-describedby={undefined}>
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
              <VideoStage key={video.path} ref={stage} path={video.path} onDownload={() => onDownload(video)}
                rate={rate} rememberVolume={prefs.rememberVolume}
                onEnded={() => hasNext && prefs.autoplayNext && onIndex(index + 1)} />
              {osd && <p key={osd.id} className={styles.osd} role="status">{osd.text}</p>}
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
