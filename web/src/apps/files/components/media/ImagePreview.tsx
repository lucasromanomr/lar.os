import { ChevronLeft, ChevronRight, Download, X } from "@/design/icons";
import { Dialog } from "radix-ui";
import { useState, type KeyboardEvent, type MouseEvent } from "react";
import { IconButton, cx } from "@/design";
import { downloadUrl, type FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { focusContent } from "./focusContent";
import styles from "./Viewer.module.css";

export type ImagePreviewProps = {
  /** The images of the folder, in the order shown, and the one on screen. */
  images: FileEntry[];
  index: number;
  onIndex: (index: number) => void;
  onClose: () => void;
  onDownload: (entry: FileEntry) => void;
};

/** Full-window dark layer showing one image, with previous/next, double-click zoom and download. */
export function ImagePreview({ images, index, onIndex, onClose, onDownload }: ImagePreviewProps) {
  const image = images[index];
  // Double click (or double tap) zooms in 2× around the point and back; a new image starts unzoomed.
  const [zoom, setZoom] = useState<{ path: string; origin: string } | null>(null);
  if (!image) return null;
  const zoomed = zoom?.path === image.path;
  const toggleZoom = (event: MouseEvent<HTMLImageElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    const x = ((event.clientX - box.left) / box.width) * 100;
    const y = ((event.clientY - box.top) / box.height) * 100;
    setZoom(zoomed ? null : { path: image.path, origin: `${x}% ${y}%` });
  };
  const hasPrev = index > 0;
  const hasNext = index < images.length - 1;
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "ArrowLeft" && hasPrev) onIndex(index - 1);
    if (event.key === "ArrowRight" && hasNext) onIndex(index + 1);
  };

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
              <Dialog.Title className={`${styles.title} truncate`}>{image.name}</Dialog.Title>
              <p className={styles.position}>{t("files.preview.position", { n: index + 1, total: images.length })}</p>
            </div>
            <IconButton label={t("files.download")} onClick={() => onDownload(image)}>
              <Download aria-hidden="true" />
            </IconButton>
          </header>
          <div className={styles.stage} data-allow-zoom>
            {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- zoom is a pointer extra; the image stays fully visible without it */}
            <img key={image.path} className={cx(styles.image, zoomed && styles.zoomed)} style={zoomed ? { transformOrigin: zoom.origin } : undefined}
              src={downloadUrl(image.path, true)} alt={image.name} onDoubleClick={toggleZoom} />
            {hasPrev && (
              <IconButton className={styles.prev} label={t("files.preview.previous")} size="lg" onClick={() => onIndex(index - 1)}>
                <ChevronLeft aria-hidden="true" />
              </IconButton>
            )}
            {hasNext && (
              <IconButton className={styles.next} label={t("files.preview.next")} size="lg" onClick={() => onIndex(index + 1)}>
                <ChevronRight aria-hidden="true" />
              </IconButton>
            )}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
