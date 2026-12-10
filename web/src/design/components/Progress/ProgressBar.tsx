import { cx } from "../../lib/cx";
import { clampPercent, usageLevel } from "./level";
import styles from "./Progress.module.css";

export type ProgressBarProps = {
  percent: number;
  /** Accessible name ("Memory", "Disk /"). */
  label: string;
  /** usage = turns amber/red when high; accent = always the accent colour (transfers). */
  kind?: "usage" | "accent";
  /** Fixed colour (CSS value) instead of the automatic one, e.g. a per-core hue. */
  color?: string;
  className?: string;
};

/** Thin rounded bar for usage and progress. */
export function ProgressBar({ percent, label, kind = "usage", color, className }: ProgressBarProps) {
  const value = clampPercent(percent);
  const level = kind === "usage" ? usageLevel(value) : "normal";
  return (
    <div
      className={cx(styles.bar, styles[level], className)}
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(value)}
    >
      <div className={styles.fill} style={{ width: `${value}%`, background: color }} />
    </div>
  );
}
