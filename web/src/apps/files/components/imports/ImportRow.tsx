import { HardDriveDownload, X } from "@/design/icons";
import type { ImportJob } from "@/api/imports";
import { AppIcon, IconButton, ProgressBar } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { currentName, isOpen, jobPercent } from "../../lib/imports";
import { baseName } from "../../lib/path";
import { locationTitle } from "../../lib/places";
import styles from "./Imports.module.css";

export type ImportRowProps = { job: ImportJob; onCancel: (id: number) => void };

/** "12 of 120 files · 3 skipped · 1 failed" while running, and the outcome once finished. */
export function jobCounts(job: ImportJob): string {
  const parts = [job.filesTotal > 0 ? t("files.import.filesOf", { n: job.filesDone, total: job.filesTotal }) : t("files.import.scanning")];
  if (job.filesSkipped > 0) parts.push(t("files.import.skipped", { n: job.filesSkipped }));
  if (job.filesFailed > 0) parts.push(t("files.import.failed", { n: job.filesFailed }));
  return parts.join(" · ");
}

function statusLine(job: ImportJob): string {
  if (job.status === "queued") return t("files.import.status.queued");
  if (job.status === "running") {
    const name = currentName(job);
    const bytes = `${formatBytes(job.bytesDone, locale)} / ${formatBytes(job.bytesTotal, locale)}`;
    return name ? `${bytes} · ${name}` : bytes;
  }
  return t(`files.import.status.${job.status}`);
}

/** One import: from where to where, progress, counts, errors and Cancel. */
export function ImportRow({ job, onCancel }: ImportRowProps) {
  const open = isOpen(job);
  const destination = locationTitle({ kind: "dir", path: job.destination });
  return (
    <li className={styles.job} data-status={job.status}>
      <AppIcon icon={HardDriveDownload} tone="orange" size={28} />
      <div className={styles.body}>
        <p className={`${styles.name} truncate`}>{t("files.import.fromTo", { from: baseName(job.source), to: destination })}</p>
        {job.status === "running" && <ProgressBar kind="accent" label={t("files.import.progress")} percent={jobPercent(job)} />}
        <p className={`${styles.status} truncate`}>{statusLine(job)}</p>
        <p className={styles.status}>{jobCounts(job)}</p>
        {job.errors.length > 0 && (
          <details className={styles.errors}>
            <summary>{t("files.import.showErrors", { n: job.errors.length })}</summary>
            <ul>{job.errors.map((line) => <li key={line} className="truncate" title={line}>{line}</li>)}</ul>
          </details>
        )}
      </div>
      {open && (
        <IconButton label={t("files.import.cancel")} size="sm" variant="ghost" onClick={() => onCancel(job.id)}>
          <X aria-hidden="true" />
        </IconButton>
      )}
    </li>
  );
}
