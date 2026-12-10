import { ShieldAlert } from "@/design/icons";
import { useState } from "react";
import { jobsApi, type AppUpdateDto } from "@/api/appJobs";
import type { AppDto } from "@/api/apps";
import { apiErrorText } from "@/api/errorKey";
import { PermissionConsent } from "@/apps/store/install/PermissionConsent";
import { PermissionList } from "@/apps/store/install/PermissionList";
import { Button, Sheet, SheetFooter } from "@/design";
import { t } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import styles from "./Manage.module.css";

type Props = {
  app: AppDto;
  /** An update with `approvalRequired`: its permissions are listed and sent back once allowed. */
  update: AppUpdateDto;
  open: boolean;
  onOpenChange: (open: boolean) => void;
};

/**
 * Asks before an update that needs the user's approval: a new file for an app with host-level
 * power, or one that asks for more than before. Automatic updates wait for this too.
 */
export function UpdateApprovalSheet({ app, update, open, onOpenChange }: Props) {
  const [allowed, setAllowed] = useState(false);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const close = (next: boolean) => {
    if (!next) {
      setAllowed(false);
      setError(null);
    }
    onOpenChange(next);
  };
  const start = () => {
    setSending(true);
    setError(null);
    jobsApi.update(app.id, update.permissions).then(
      (ticket) => (noteStarted(queuedJob(ticket, "update")), setSending(false), close(false)),
      (e: unknown) => (setSending(false), setError(apiErrorText(e, {}, "installed.actionFailed"))),
    );
  };

  return (
    <Sheet open={open} onOpenChange={close} title={t("installed.approval.title", { name: app.name })} description={t("installed.approval.description")} closeLabel={t("common.close")}>
      <div className={styles.approval}>
        <p className={styles.approvalWhy}>
          <ShieldAlert aria-hidden="true" /> {t("installed.approval.why")}
        </p>
        <PermissionList permissions={update.permissions} />
        <PermissionConsent checked={allowed} onChange={setAllowed} />
      </div>
      <SheetFooter
        cancel={t("common.cancel")}
        start={
          error && (
            <p className={styles.error} role="alert">
              {error}
            </p>
          )
        }
      >
        <Button variant="primary" disabled={!allowed || sending} onClick={start}>
          {t("installed.approval.confirm")}
        </Button>
      </SheetFooter>
    </Sheet>
  );
}
