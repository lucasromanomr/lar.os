import { useState } from "react";
import { backupsApi } from "@/api/backups";
import type { SnapshotDto } from "@/api/generated/SnapshotDto";
import { Button, Dialog } from "@/design";
import { locale, t } from "@/i18n";
import { useAction } from "../useAction";
import { formatWhen } from "./backupText";
import styles from "./Backups.module.css";

type Props = { planId: number; snapshot: SnapshotDto; onClose: () => void };

/** Confirm a single rehearsal. The server reports the outcome even when this dialog closes. */
export function AppTrialDialog({ planId, snapshot, onClose }: Props) {
  const { run, busy, error } = useAction();
  const [passed, setPassed] = useState(false);
  const start = () => {
    if (busy) return;
    void run("trial", async () => {
      await backupsApi.testApp(planId, snapshot.id);
      setPassed(true);
    });
  };
  const started = Boolean(busy || passed || error);
  const action = busy ? null : (
    <Button variant="primary" onClick={start}>{t(error ? "common.retry" : "settings.backups.trial.start")}</Button>
  );
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.backups.trial.title")}
      description={t(started ? "settings.backups.trial.copy" : "settings.backups.trial.hint", { when: formatWhen(snapshot.time, locale) })}
      actions={<>
        <Button onClick={onClose}>{t(started ? "common.close" : "common.cancel")}</Button>
        {!passed && action}
      </>}>
      {error ? <p role="alert" className={styles.error}>{error}</p> : (
        <p role="status" className={styles.note}>
          {t(passed ? "settings.backups.trial.passed" : busy ? "settings.backups.trial.running" : "settings.backups.trial.scope")}
        </p>
      )}
    </Dialog>
  );
}
