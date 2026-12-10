import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import { clampPercent, usageLevel } from "./level";
import styles from "./Progress.module.css";

export type RingProps = {
  percent: number;
  label: string;
  /** Diameter in px. */
  size?: number;
  /** Stroke width in px. */
  thickness?: number;
  /** Text in the middle; defaults to nothing. */
  children?: ReactNode;
  color?: string;
  className?: string;
};

/** Circular gauge (storage widget, iPhone server card). Starts at 12 o'clock, clockwise. */
export function Ring({ percent, label, size = 64, thickness = 7, children, color, className }: RingProps) {
  const value = clampPercent(percent);
  const radius = (size - thickness) / 2;
  const circumference = 2 * Math.PI * radius;
  return (
    <div
      className={cx(styles.ring, styles[usageLevel(value)], className)}
      style={{ width: size, height: size }}
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(value)}
    >
      <svg viewBox={`0 0 ${size} ${size}`} width={size} height={size} aria-hidden="true">
        <circle className={styles.ringTrack} cx={size / 2} cy={size / 2} r={radius} strokeWidth={thickness} />
        <circle
          className={styles.ringFill}
          cx={size / 2}
          cy={size / 2}
          r={radius}
          strokeWidth={thickness}
          strokeDasharray={circumference}
          strokeDashoffset={circumference * (1 - value / 100)}
          style={color ? { stroke: color } : undefined}
        />
      </svg>
      {children !== undefined && <span className={styles.ringLabel}>{children}</span>}
    </div>
  );
}
