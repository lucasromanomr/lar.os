import { ChevronLeft, ChevronRight, Download, X } from "@/design/icons";
import { Dialog } from "radix-ui";
import type { KeyboardEvent } from "react";
import { IconButton } from "@/design";
import { downloadUrl, type FileEntry } from "@/api/files";
import { t } from "@/i18n";
import styles from "./ImagePreview.module.css";

export type ImagePreviewProps = {
  /** The images of the folder, in the order shown, and the one on screen. */
  images: FileEntry[];
  index: number;
  onIndex: (index: number) => void;
  onClose: () => void;
  onDownload: (entry: FileEntry) => void;
};

/** Full-window dark layer showing one image, with previous/next and download. */
export function ImagePreview({ images, index, onIndex, onClose, onDownload }: ImagePreviewProps) {
  const image = images[index];
  if (!image) return null;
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
        <Dialog.Content className={styles.content} onKeyDown={onKeyDown} aria-describedby={undefined}>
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
          <div className={styles.stage}>
            <img key={image.path} className={styles.image} src={downloadUrl(image.path, true)} alt={image.name} />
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
