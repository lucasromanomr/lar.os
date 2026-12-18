import { CircleAlert, CircleCheck, Download, Info, RefreshCw, RotateCw, SlidersHorizontal, Square, Trash2, TriangleAlert } from "@/design/icons";
import type { CSSProperties, ReactNode } from "react";
import type { JobDto, PresenceDto } from "@/api/appJobs";
import { cx, ProgressBar } from "@/design";
import { t } from "@/i18n";
import { GHOST_OPACITY, jobPresence, type PresenceIcon as GlyphName, presenceBadge } from "./presence";
import { isFinished } from "./jobs";
import styles from "./PresenceIcon.module.css";

const GLYPHS: Record<GlyphName, typeof Download> = { Download, RefreshCw, SlidersHorizontal, Trash2, CircleCheck, Square, RotateCw, TriangleAlert, CircleAlert, Info };

type Props = {
  presence: PresenceDto;
  /** 0 to 1 while a job runs, else null. */
  progress: number | null;
  /** Still being installed: drawn faint. */
  ghost?: boolean;
  /** Small list icons show progress only. Their rows already carry the status. */
  compact?: boolean;
  children: ReactNode;
};

/** One visual for the shell, catalog and Apps. A queued job has no measured progress yet. */
export function PresenceIcon({ presence, progress, ghost, compact, children }: Props) {
  const badge = presenceBadge(presence);
  const Glyph = GLYPHS[badge.icon];
  const percent = progress === null || progress <= 0 ? null : progress * 100;
  return (
    <span className={styles.wrap} style={{ "--ghost": ghost ? GHOST_OPACITY : 1 } as CSSProperties}>
      <span className={styles.icon}>{children}</span>
      {(progress !== null || badge.busy) && <ProgressBar kind="overlay" label={t(badge.labelKey)} percent={percent} />}
      {!compact && presence !== "running" && (
        <span className={cx(styles.badge, styles[badge.tone], badge.busy && styles.busy)} title={t(badge.labelKey)} role="img" aria-label={t(badge.labelKey)}>
          <Glyph />
        </span>
      )}
    </span>
  );
}

/** Overlay a live job on a row or header icon, leaving the normal icon alone while idle. */
export function JobIcon({ job, children }: { job?: JobDto; children: ReactNode }) {
  if (!job || isFinished(job.phase)) return children;
  return (
    <PresenceIcon compact ghost={job.kind === "install"} presence={jobPresence(job.kind, job.phase)} progress={job.progress}>
      {children}
    </PresenceIcon>
  );
}
