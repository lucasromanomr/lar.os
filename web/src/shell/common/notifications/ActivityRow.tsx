import type { JobDto } from "@/api/appJobs";
import { Ring, Spinner } from "@/design";
import { ChevronRight, CircleAlert, CircleCheck, Info, TriangleAlert } from "@/design/icons";
import { locale, t } from "@/i18n";
import { InstalledAddress } from "@/lib/appJobs/InstalledAddress";
import { isFinished, percent, phaseKey } from "@/lib/appJobs/jobs";
import { usePresence } from "@/lib/appJobs/usePresence";
import { jobPresence, presenceBadge } from "@/lib/appJobs/presence";
import styles from "./Activity.module.css";

type Row = {
  title: string;
  subtitle: string;
  state: "running" | "success" | "error" | "warning" | "info";
  progress?: number;
  onView?: () => void;
};

const icons = { success: CircleCheck, error: CircleAlert, warning: TriangleAlert, info: Info };
const percentage = new Intl.NumberFormat(locale, { style: "percent" });

function StatusIcon({ state, progress, subtitle }: Row) {
  if (state !== "running") {
    const Icon = icons[state];
    return <Icon className={styles.glyph} data-tone={state} aria-hidden="true" />;
  }
  if (progress === undefined) return <Spinner label={subtitle} size={22} />;
  return <Ring label={subtitle} size={24} thickness={3} percent={progress} color="var(--accent)" />;
}

/** One compact activity, used both in the banner and in the center. */
export function ActivityRow(props: Row) {
  const { title, subtitle, progress, onView } = props;
  const content = (
    <>
      <StatusIcon {...props} />
      <span className={styles.text}>
        <span className="truncate">{title}</span>
        <span className={styles.detail}>
          <span className="truncate">{subtitle}</span>
          {progress !== undefined && <span className="tabular">{percentage.format(progress / 100)}</span>}
        </span>
      </span>
    </>
  );
  if (!onView) return <div className={styles.row}>{content}</div>;
  return (
    <button type="button" className={styles.row} onClick={onView} title={title}>
      {content}
      <ChevronRight className={styles.chevron} aria-hidden="true" />
    </button>
  );
}

export function JobRow({ job, onView }: { job: JobDto; onView: () => void }) {
  const { kind, phase } = job;
  const installed = kind === "install" && phase === "done";
  const presence = usePresence();
  if (kind === "install" && phase === "done" && presence.apps.some((a) => a.appId === job.appId && a.presence === "unavailable")) {
    return <div className={styles.installResult}><ActivityRow title={job.appName || job.appId} subtitle={t("apps.store.readiness.late")} state="warning" onView={onView} /><InstalledAddress appId={job.appId} /></div>;
  }
  const running = !isFinished(phase);
  const subtitle = phase === "done" || phase === "failed" ? t(`activity.${phase}.${kind}`)
    : phase === "queued" ? t(presenceBadge(jobPresence(kind)).labelKey) : t(phaseKey(phase));
  const progress = running && job.progress > 0 ? percent(job) : undefined;
  const row = (
    <ActivityRow
      title={job.appName || job.appId}
      subtitle={subtitle}
      state={running ? "running" : phase === "done" ? "success" : "error"}
      progress={progress}
      onView={onView}
    />
  );
  return installed ? <div className={styles.installResult}>{row}<InstalledAddress appId={job.appId} /></div> : row;
}
