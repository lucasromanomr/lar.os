import { Button, Dialog, Spinner } from "@/design";
import type { FileEntry } from "@/api/files";
import { readTextStart } from "@/api/fileText";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import styles from "./OpenWith.module.css";

export type TextPreviewProps = { entry: FileEntry; onClose: () => void; onDownload: () => void };

/** Read-only view of a text file (its first 512 KB), monospaced, keeping its lines. */
export function TextPreview({ entry, onClose, onDownload }: TextPreviewProps) {
  const read = useAsync(`text\n${entry.path}`, () => readTextStart(entry.path));
  const body = read.data ? (
    <>
      <pre className={styles.text}>{read.data.text}</pre>
      {read.data.truncated && <p className={styles.note}>{t("files.text.truncated")}</p>}
    </>
  ) : read.failed ? (
    <p role="alert" className={styles.note}>{t("files.text.failed")}</p>
  ) : (
    <Spinner label={t("common.loading")} />
  );
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={entry.name}
      actions={<><Button onClick={onDownload}>{t("files.download")}</Button><Button variant="primary" onClick={onClose}>{t("files.share.done")}</Button></>}>
      {body}
    </Dialog>
  );
}
