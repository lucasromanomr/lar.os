import { useState } from "react";
import { protectionApi } from "@/api/appProtection";
import { backupsApi } from "@/api/backups";
import type { AppProtectionDto } from "@/api/generated/AppProtectionDto";
import type { AppRecoveryPointDto } from "@/api/generated/AppRecoveryPointDto";
import { Button, Card, Dialog, Section } from "@/design";
import { locale, t } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import { failureText, type SaveState } from "./advanced/useSaveSettings";
import { SaveFeedback } from "./SaveFeedback";
import styles from "./AppSettings.module.css";

type Props = { data: AppProtectionDto; appId: string; disabled: boolean; onBackups: () => void };
type Review = { point: AppRecoveryPointDto; inPlace: boolean };

function title(point: AppRecoveryPointDto): string {
  const date = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(point.createdAt));
  return [date, point.version, point.snapshot.slice(0, 8)].filter(Boolean).join(" · ");
}

/** Data replacement always requires a separate explicit confirmation of the exact snapshot. */
export function RecoveryPoints({ data, appId, disabled, onBackups }: Props) {
  const [review, setReview] = useState<Review | null>(null);
  const [state, setState] = useState<SaveState>("idle");
  const [folder, setFolder] = useState<string | null>(null);
  const confirm = async ({ point, inPlace }: Review) => {
    setReview(null);
    setState("sending");
    setFolder(null);
    try {
      if (inPlace) {
        const job = await protectionApi.recover(appId, { planId: point.planId, snapshot: point.snapshot, confirmed: true });
        noteStarted(queuedJob(job, "rollback"));
        setState(job);
      } else {
        const restored = await backupsApi.restore(point.planId, point.snapshot, "folder");
        setFolder(restored.folder);
        setState("idle");
      }
    } catch (error) {
      setState({ error: failureText(error) });
    }
  };
  return (
    <Section inset={false} title={t("installed.protection.history")}>
      <p className={styles.hint}>{t(data.points.length ? "installed.protection.retention" : "installed.protection.empty")}</p>
      <SaveFeedback state={state} changed={false} />
      {folder && (
        <Card className={styles.choice}>
          <p role="status">{t("installed.protection.started")}</p>
          <p className={styles.path}>{folder}</p>
          <Button size="sm" onClick={onBackups}>{t("installed.protection.follow")}</Button>
        </Card>
      )}
      {data.points.map((point, index) => (
        <Card key={point.snapshot} className={styles.choice}>
          <h4>{title(point)}</h4>
          {point.images.map((image) => <p key={image} className={styles.path}>{image}</p>)}
          <p className={styles.path}>{t("installed.protection.fingerprint", { hash: point.configuration })}</p>
          {point.skipped.length > 0 && <strong>{t("installed.protection.skipped")}</strong>}
          {point.skipped.map((path) => <p key={path} className={styles.path}>{path}</p>)}
          <Button size="sm" disabled={disabled || state === "sending"} onClick={() => setReview({ point, inPlace: false })}>
            {t("installed.protection.files")}
          </Button>
          {index === 0 && (data.canRestoreLatest ? (
            <Button size="sm" disabled={disabled || state === "sending"} onClick={() => setReview({ point, inPlace: true })}>
              {t("installed.protection.restore")}
            </Button>
          ) : <p className={styles.hint}>{t("installed.protection.separateOnly")}</p>)}
        </Card>
      ))}
      {review && (
        <Dialog
          open onOpenChange={() => setReview(null)}
          title={t(review.inPlace ? "installed.protection.restore" : "installed.protection.files")}
          description={t(review.inPlace ? "installed.protection.confirm" : "installed.protection.copyHint")}
          actions={
            <>
              <Button onClick={() => setReview(null)}>{t("common.cancel")}</Button>
              <Button variant={review.inPlace ? "danger" : "primary"} disabled={disabled} onClick={() => void confirm(review)}>
                {t(review.inPlace ? "installed.protection.replace" : "installed.protection.extract")}
              </Button>
            </>
          }
        >
          <p className={styles.path}>{title(review.point)}</p>
          {review.inPlace && <p className={styles.path}>{data.included[1]}</p>}
        </Dialog>
      )}
    </Section>
  );
}
