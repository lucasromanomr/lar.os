import { Button, Dialog, ListGroup, ListRow, Spinner } from "@/design";
import { filesApi, type FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { sharingText, sizeText, whereText } from "../../lib/infoText";
import { dateText, kindText } from "../../lib/messages";
import { useShareMark } from "../../hooks/useShared";
import { FileIcon } from "../FileIcon";
import styles from "./InfoDialog.module.css";

export type InfoDialogProps = { entry: FileEntry; onClose: () => void };

/** "Get Info": kind, size (a folder's is counted on the server), place and date of one item. */
export function InfoDialog({ entry, onClose }: InfoDialogProps) {
  const isDir = entry.kind === "dir";
  const mark = useShareMark(entry.path);
  const info = useAsync(`info\n${entry.path}`, () => (isDir ? filesApi.info(entry.path) : Promise.resolve(undefined)));
  const size = sizeText(entry, info.data);
  const sizeValue = size ?? (info.failed ? t("files.info.unknown") : <Spinner size={14} label={t("common.loading")} />);
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("files.info.title", { name: entry.name })} actions={<Button variant="primary" onClick={onClose}>{t("files.share.done")}</Button>}>
      <div className={styles.head}>
        <FileIcon entry={entry} size={64} thumbnail />
        <div className={styles.name}>
          <strong>{entry.name}</strong>
          <span>{kindText(entry)}</span>
        </div>
      </div>
      <ListGroup>
        <ListRow title={t("files.info.size")} trailing={sizeValue} />
        <ListRow title={t("files.info.where")} trailing={whereText(entry.path)} />
        <ListRow title={t("files.info.modified")} trailing={dateText(entry.modified)} />
        <ListRow title={t("files.info.sharing")} trailing={sharingText(mark)} />
      </ListGroup>
      {info.data?.mountedBy?.length ? (
        <ListGroup title={t("files.info.mountedBy")} footer={t("files.info.mountedHint")}>
          {Array.from(new Set(info.data.mountedBy), (name) => <ListRow key={name} title={name} />)}
        </ListGroup>
      ) : null}
    </Dialog>
  );
}
