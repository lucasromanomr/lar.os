import { Download, X, ZoomIn, ZoomOut } from "@/design/icons";
import { Dialog } from "radix-ui";
import { useCallback, useState, type KeyboardEvent } from "react";
import { IconButton, Spinner } from "@/design";
import { downloadUrl, type FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { usePdf } from "../../hooks/usePdf";
import { PDF_ZOOMS, stepZoom } from "../../lib/pdfLayout";
import { focusContent } from "../media/focusContent";
import { PdfPages } from "./PdfPages";
import viewer from "../media/Viewer.module.css";
import styles from "./Pdf.module.css";

const MIN_ZOOM = PDF_ZOOMS[0];
const MAX_ZOOM = PDF_ZOOMS[PDF_ZOOMS.length - 1] ?? MIN_ZOOM;

export type PdfViewerProps = { entry: FileEntry; onClose: () => void; onDownload: () => void };

/** Full-screen PDF reader: pages fit the width, load as they scroll in, and zoom in steps. */
export function PdfViewer({ entry, onClose, onDownload }: PdfViewerProps) {
  const { doc, failed } = usePdf(downloadUrl(entry.path, true));
  const [zoom, setZoom] = useState(1);
  const [page, setPage] = useState(1);
  const onPage = useCallback((n: number) => setPage(n), []);
  const zoomBy = (direction: 1 | -1) => setZoom((z) => stepZoom(z, direction));
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "+" || event.key === "=") zoomBy(1);
    if (event.key === "-") zoomBy(-1);
  };
  const body = doc ? (
    <PdfPages doc={doc} zoom={zoom} onPage={onPage} />
  ) : failed ? (
    <p role="alert" className={styles.message}>{t("files.pdf.failed")}</p>
  ) : (
    <div className={styles.message}><Spinner label={t("common.loading")} /></div>
  );
  return (
    <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className={viewer.overlay} />
        <Dialog.Content className={viewer.content} onKeyDown={onKeyDown} onOpenAutoFocus={focusContent} aria-describedby={undefined}>
          <header className={viewer.bar}>
            <IconButton label={t("files.preview.close")} onClick={onClose}><X aria-hidden="true" /></IconButton>
            <div className={viewer.titles}>
              <Dialog.Title className={`${viewer.title} truncate`}>{entry.name}</Dialog.Title>
              {doc && <p className={viewer.position} aria-live="polite">{t("files.preview.position", { n: page, total: doc.numPages })}</p>}
            </div>
            <IconButton label={t("files.pdf.zoomOut")} disabled={zoom <= MIN_ZOOM} onClick={() => zoomBy(-1)}><ZoomOut aria-hidden="true" /></IconButton>
            <IconButton label={t("files.pdf.zoomIn")} disabled={zoom >= MAX_ZOOM} onClick={() => zoomBy(1)}><ZoomIn aria-hidden="true" /></IconButton>
            <IconButton label={t("files.download")} onClick={onDownload}><Download aria-hidden="true" /></IconButton>
          </header>
          {body}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
