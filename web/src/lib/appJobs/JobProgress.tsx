import type { JobDto } from "@/api/appJobs";
import { ProgressBar } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { percent, phaseKey } from "./jobs";
import styles from "./JobProgress.module.css";

/** A running job: what it does now, a bar, and bytes while images download. */
export function JobProgress({ job, compact }: { job: JobDto; compact?: boolean }) {
  const phase = t(phaseKey(job.phase));
  const bytes =
    job.phase === "pulling" && job.bytesTotal > 0
      ? t("jobs.bytes", { done: formatBytes(job.bytesDone, locale), total: formatBytes(job.bytesTotal, locale) })
      : "";
  return (
    <div className={compact ? styles.compact : styles.progress}>
      <ProgressBar percent={job.progress > 0 ? percent(job) : null} label={phase} kind="accent" />
      <p className={styles.text}>
        <span>{phase}</span>
        {!compact && bytes && <span className={styles.muted}>{bytes}</span>}
      </p>
    </div>
  );
}
