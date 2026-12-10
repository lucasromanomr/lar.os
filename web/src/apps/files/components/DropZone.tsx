import { CloudUpload } from "@/design/icons";
import { useRef, useState, type DragEvent, type ReactNode } from "react";
import { cx } from "@/design";
import { t } from "@/i18n";
import { carriesFiles, droppedItems, type FsEntry } from "../lib/dropped";
import styles from "./DropZone.module.css";

export type DropZoneProps = {
  /** Folder name shown in the hint; null disables dropping (the Trash). */
  target: string | null;
  /** Loose files, and folders still to be read (see `readFolder`). */
  onFiles: (files: File[], folders: FsEntry[]) => void;
  children: ReactNode;
};

/** Accepts files dragged from the computer and shows a frame while they hover. */
export function DropZone({ target, onFiles, children }: DropZoneProps) {
  const [over, setOver] = useState(false);
  // dragenter/dragleave fire for every child; count them to know when the drag really left.
  const depth = useRef(0);
  const accepts = (event: DragEvent) => target !== null && carriesFiles(Array.from(event.dataTransfer.types));

  const handlers = {
    onDragEnter: (event: DragEvent) => {
      if (!accepts(event)) return;
      depth.current += 1;
      setOver(true);
    },
    onDragOver: (event: DragEvent) => {
      if (!accepts(event)) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "copy";
    },
    onDragLeave: (event: DragEvent) => {
      if (!accepts(event)) return;
      depth.current = Math.max(0, depth.current - 1);
      if (depth.current === 0) setOver(false);
    },
    onDrop: (event: DragEvent) => {
      if (!accepts(event)) return;
      event.preventDefault();
      depth.current = 0;
      setOver(false);
      const { files, folders } = droppedItems(event.dataTransfer.items);
      onFiles(files, folders);
    },
  };

  return (
    <div className={styles.zone} {...handlers}>
      {children}
      {over && (
        <div className={cx(styles.overlay, "sq")} aria-hidden="true">
          <CloudUpload className={styles.icon} />
          <p>{t("files.drop.title", { folder: target ?? "" })}</p>
        </div>
      )}
    </div>
  );
}
