import { Cloud, Plus } from "@/design/icons";
import type { ReactNode } from "react";
import { Button, EmptyState, IconButton, ListGroup, Spinner } from "@/design";
import { t } from "@/i18n";
import { useCloudDrives } from "../../hooks/useCloudDrives";
import { useDriveActions } from "../../hooks/useDriveActions";
import { ConfirmDialog } from "../ConfirmDialog";
import { Notice } from "../Notice";
import { Toolbar } from "../Toolbar";
import { ConnectDriveDialog } from "./ConnectDriveDialog";
import { DriveRow } from "./DriveRow";
import viewStyles from "../FolderView.module.css";
import styles from "./Cloud.module.css";

export type CloudViewProps = {
  leading: ReactNode;
  notice: string | null;
  onNotice: (text: string | null) => void;
  onOpen: (path: string) => void;
};

/** "Cloud": the Google Drive accounts, their state, and connecting a new one. */
export function CloudView({ leading, notice, onNotice, onOpen }: CloudViewProps) {
  const drives = useCloudDrives();
  const actions = useDriveActions(drives.reload, onNotice);
  const { dialog, setDialog } = actions;
  const list = drives.data?.drives ?? [];
  const missing = drives.data?.missingPackages ?? [];
  const add = <Button variant="primary" icon={<Plus aria-hidden="true" />} onClick={() => setDialog({ kind: "add" })}>{t("files.cloud.add")}</Button>;

  const addIcon = (
    <IconButton label={t("files.cloud.add")} variant="accent" onClick={() => setDialog({ kind: "add" })}>
      <Plus aria-hidden="true" />
    </IconButton>
  );

  let body: ReactNode;
  if (drives.failed && !drives.data) {
    body = <EmptyState icon={Cloud} title={t("files.loadFailed")} actions={<Button onClick={drives.reload}>{t("common.retry")}</Button>} />;
  } else if (!drives.data) {
    body = <div className={viewStyles.center}><Spinner label={t("common.loading")} /></div>;
  } else if (list.length === 0) {
    body = <EmptyState icon={Cloud} title={t("files.cloud.emptyTitle")} description={t("files.cloud.emptyHint")} actions={add} />;
  } else {
    body = (
      <ListGroup className={styles.list}>
        {list.map((drive) => <DriveRow key={drive.id} drive={drive} actions={actions} onOpen={onOpen} />)}
      </ListGroup>
    );
  }

  return (
    <>
      <Toolbar leading={leading} title={<h2 className={viewStyles.title}>{t("files.cloud.title")}</h2>} actions={list.length > 0 ? addIcon : undefined} />
      <section className={viewStyles.content} aria-label={t("files.cloud.title")}>
        {missing.length > 0 && <p className={styles.warning} role="status">{t("files.cloud.missingAll", { packages: missing.join(", ") })}</p>}
        {body}
      </section>
      {notice && <Notice text={notice} onDismiss={() => onNotice(null)} />}
      {(dialog?.kind === "add" || dialog?.kind === "reconnect") && (
        <ConnectDriveDialog reconnect={dialog.kind === "reconnect" ? dialog.start : null} onChanged={drives.reload} onClose={() => setDialog(null)} />
      )}
      {dialog?.kind === "remove" && (
        <ConfirmDialog title={t("files.cloud.confirmRemove", { name: dialog.drive.name })} confirmLabel={t("files.cloud.remove")}
          onConfirm={() => void actions.remove(dialog.drive)} onClose={() => setDialog(null)} />
      )}
    </>
  );
}
