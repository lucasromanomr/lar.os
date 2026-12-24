import { useState } from "react";
import { jobsApi } from "@/api/appJobs";
import type { AppDto } from "@/api/apps";
import { isAdmin } from "@/auth/currentUser";
import { Button, Dialog, Toggle } from "@/design";
import { t } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import styles from "./Manage.module.css";
import { RemovalPublicNames } from "./RemovalPublicNames";

type Props = { app: AppDto; open: boolean; onOpenChange: (open: boolean) => void };

/** Asks before removing an app; its data stays unless the user also asks to delete it. */
export function RemoveDialog({ app, open, onOpenChange }: Props) {
  const [deleteData, setDeleteData] = useState(false);
  const [sending, setSending] = useState(false);
  const [failed, setFailed] = useState(false);

  const remove = () => {
    setSending(true);
    setFailed(false);
    jobsApi.remove(app.id, deleteData).then(
      (ticket) => (noteStarted(queuedJob(ticket, "remove")), setSending(false), onOpenChange(false)),
      () => (setSending(false), setFailed(true)),
    );
  };

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t("installed.removeDialog.title", { name: app.name })}
      description={t("installed.removeDialog.description")}
      actions={
        <>
          <Button variant="plain" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button variant="danger" disabled={sending} onClick={remove}>
            {t("installed.remove")}
          </Button>
        </>
      }
    >
      {open && isAdmin() && <RemovalPublicNames appId={app.id} />}
      <label className={styles.toggleRow}>
        <span>
          {t("installed.removeDialog.deleteData")}
          <span className={styles.hint}>{t("installed.removeDialog.deleteDataHint")}</span>
        </span>
        <Toggle checked={deleteData} onChange={setDeleteData} label={t("installed.removeDialog.deleteData")} />
      </label>
      {failed && <p className={styles.error}>{t("installed.actionFailed")}</p>}
    </Dialog>
  );
}
