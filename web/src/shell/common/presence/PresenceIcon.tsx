import { CircleAlert, CircleCheck, Download, Info, RefreshCw, RotateCw, SlidersHorizontal, Square, Trash2, TriangleAlert } from "@/design/icons";
import type { CSSProperties, ReactNode } from "react";
import type { PresenceDto } from "@/api/generated/PresenceDto";
import { cx } from "@/design";
import { t } from "@/i18n";
import { GHOST_OPACITY, type PresenceIcon as GlyphName, presenceBadge } from "@/lib/appJobs/presence";
import styles from "./PresenceIcon.module.css";

const GLYPHS: Record<GlyphName, typeof Download> = { Download, RefreshCw, SlidersHorizontal, Trash2, CircleCheck, Square, RotateCw, TriangleAlert, CircleAlert, Info };

type Props = {
  presence: PresenceDto;
  /** 0 to 1 while a job runs, else null. */
  progress: number | null;
  /** Still being installed: drawn faint. */
  ghost?: boolean;
  /** The app icon itself. */
  children: ReactNode;
};

/**
 * An installed app's icon with what is happening to it: faint while it is still being
 * installed, a thin progress bar while a job runs, and a status badge in the corner for every
 * state but running (installing, updating, stopped, error...).
 */
export function PresenceIcon({ presence, progress, ghost, children }: Props) {
  const badge = presenceBadge(presence);
  const Glyph = GLYPHS[badge.icon];
  const percent = progress === null ? null : Math.round(Math.min(1, Math.max(0, progress)) * 100);
  return (
    <span className={styles.wrap} style={{ "--ghost": ghost ? GHOST_OPACITY : 1 } as CSSProperties}>
      <span className={styles.icon}>{children}</span>
      {percent !== null && (
        <span className={styles.bar} role="progressbar" aria-valuenow={percent} aria-valuemin={0} aria-valuemax={100} aria-label={t(badge.labelKey)}>
          <span style={{ width: `${percent}%` }} />
        </span>
      )}
      {presence !== "running" && (
        <span className={cx(styles.badge, styles[badge.tone], badge.busy && styles.busy)} title={t(badge.labelKey)} role="img" aria-label={t(badge.labelKey)}>
          <Glyph />
        </span>
      )}
    </span>
  );
}
