import type { UpdateProgressDto } from "@/api/generated/UpdateProgressDto";
import { Badge, Button, ProgressBar, Sheet, SheetFooter } from "@/design";
import { locale, t } from "@/i18n";
import { LogConsole } from "../appJobs/JobLogView";
import styles from "./UpdateProgressSheet.module.css";

type Props = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCloseAutoFocus?: (event: Event) => void;
  attempt: UpdateProgressDto | null;
  reconnecting: boolean;
  error: string | null;
};

const percentage = new Intl.NumberFormat(locale, { style: "percent" });

function message(attempt: UpdateProgressDto | null, reconnecting: boolean, error: string | null) {
  if (reconnecting) return t("updateProgress.reconnecting");
  if (error) return error;
  if (attempt?.outcome === "succeeded") return t("updateProgress.succeeded", { version: attempt.currentVersion });
  if (attempt?.outcome === "rolled_back") return t("updateProgress.rolledBack", { version: attempt.from ?? attempt.currentVersion });
  if (attempt?.outcome === "failed") return t("updateProgress.failed");
  if (!attempt) return t("updateProgress.starting");
  const active = attempt.steps.find((step) => step.status === "running");
  return active ? t(`updateProgress.step.${active.name}`) : t("updateProgress.starting");
}

/** The latest self-update, with its steps, live console and final result. */
export function UpdateProgressSheet({ open, onOpenChange, onCloseAutoFocus, attempt, reconnecting, error }: Props) {
  const outcome = attempt?.outcome;
  const hasVersions = attempt?.from && attempt.to;
  const announceOnly = outcome === "running" && !reconnecting && !error;
  const logState = outcome === "succeeded" ? "done" : outcome === "failed" || outcome === "rolled_back" || error ? "failed" : "live";
  return (
    <Sheet
      open={open}
      onOpenChange={onOpenChange}
      onCloseAutoFocus={onCloseAutoFocus}
      closeLabel={t("common.close")}
      title={t("updateProgress.title")}
      description={hasVersions ? t("updateProgress.versions", { from: attempt.from ?? "", to: attempt.to ?? "" }) : undefined}
    >
      <div className={styles.body}>
        <p className={announceOnly ? "sr-only" : styles.status} role="status" aria-atomic="true">{message(attempt, reconnecting, error)}</p>
        {attempt && (
          // oxlint-disable-next-line jsx-a11y/no-redundant-roles -- Safari removes unstyled lists from the accessibility tree
          <ol className={styles.steps} role="list" aria-label={t("updateProgress.steps")}>
            {attempt.steps.map(({ name, status }) => (
              <li key={name} className={styles.step} aria-current={status === "running" ? "step" : undefined}>
                <span>{t(`updateProgress.step.${name}`)}</span>
                {name === "download" && status === "running" && (
                  <div className={styles.download}>
                    <ProgressBar percent={attempt.downloadPercent} kind="accent" label={t("settings.update.progress")} />
                    <span aria-hidden="true">{percentage.format(attempt.downloadPercent / 100)}</span>
                  </div>
                )}
                <Badge tone={status === "failed" ? "danger" : status === "done" ? "success" : status === "running" ? "accent" : "neutral"} dot>
                  {t(`updateProgress.status.${status}`)}
                </Badge>
              </li>
            ))}
          </ol>
        )}
        <LogConsole lines={attempt?.lines ?? []} state={logState} />
      </div>
      <SheetFooter cancel={t("common.close")}>
        {outcome === "succeeded" && <Button variant="primary" onClick={() => window.location.reload()}>{t("updateProgress.reload")}</Button>}
      </SheetFooter>
    </Sheet>
  );
}
