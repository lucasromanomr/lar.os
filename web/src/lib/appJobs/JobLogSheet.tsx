import type { JobKindDto } from "@/api/generated/JobKindDto";
import { Badge, Button, Sheet, SheetFooter } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { InstalledAddress } from "./InstalledAddress";
import { JobLogView } from "./JobLogView";
import { JobProgress } from "./JobProgress";
import { isFinished, phaseKey } from "./jobs";
import { useAppEvents } from "./useAppEvents";
import { useJobLog } from "./useJobLog";
import styles from "./JobLog.module.css";

type Props = {
  jobId: number;
  /** The app's name, for the title until the job reports its own. */
  appName: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
};

/** Title of the log of a job of `kind`: "Install log" for installs. */
export function jobLogTitle(kind: JobKindDto | undefined): MessageKey {
  return kind === "install" ? "joblog.installTitle" : "joblog.title";
}

/** A job's live log in a sheet, with its progress while it runs: the "Install log". */
export function JobLogSheet({ jobId, appName, open, onOpenChange }: Props) {
  const log = useJobLog(open ? jobId : null);
  const live = [...useAppEvents().jobs.values()].find((j) => j.id === jobId);
  const job = log.ended && log.job ? log.job : live ?? log.job ?? undefined;
  const name = job?.appName ?? appName;
  const running = !log.ended && job && !isFinished(job.phase) ? job : undefined;
  const phase = job && <Badge tone={job.phase === "failed" ? "danger" : running ? "accent" : "success"} dot>{t(phaseKey(job.phase))}</Badge>;
  return (
    <Sheet open={open} onOpenChange={onOpenChange} size="lg" title={t(jobLogTitle(job?.kind), { name })} description={t("joblog.description")} closeLabel={t("common.close")} accessory={phase}>
      <div className={styles.sheetBody}>
        {running && <JobProgress job={running} />}
        {open && job?.kind === "install" && job.phase === "done" && <InstalledAddress appId={job.appId} />}
        <JobLogView log={log} />
      </div>
      {running ? (
        <SheetFooter start={t("joblog.backgroundHint")}>
          <Button variant="primary" onClick={() => onOpenChange(false)}>{t("joblog.background")}</Button>
        </SheetFooter>
      ) : <SheetFooter cancel={t("common.close")} />}
    </Sheet>
  );
}
