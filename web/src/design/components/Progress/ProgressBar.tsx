import { cx } from "../../lib/cx";
import { clampPercent, usageLevel } from "./level";
import styles from "./Progress.module.css";

export type ProgressBarProps = {
  /** A null value means the transfer has started without a measurement yet. */
  percent: number | null;
  /** Accessible name ("Memory", "Disk /"). */
  label: string;
  /** Usage changes colour with load. Transfers use accent, or overlay on an app icon. */
  kind?: "usage" | "accent" | "overlay";
  /** Fixed colour (CSS value) instead of the automatic one, e.g. a per-core hue. */
  color?: string;
  className?: string;
};

/** Thin rounded bar for usage and progress. */
export function ProgressBar({ percent, label, kind = "usage", color, className }: ProgressBarProps) {
  const value = percent === null ? undefined : clampPercent(percent);
  const level = kind === "usage" && value !== undefined ? usageLevel(value) : "normal";
  const fill = value === undefined ? {} : kind === "overlay" ? { transform: `scaleX(${value / 100})` } : { width: `${value}%` };
  return (
    <span
      className={cx(styles.bar, styles[level], kind === "overlay" && styles.overlay, className)}
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value === undefined ? undefined : Math.round(value)}
    >
      <span className={styles.fill} style={{ ...fill, background: color }} />
    </span>
  );
}
