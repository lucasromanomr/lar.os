import { type CSSProperties, type ReactNode, useId } from "react";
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

/**
 * Circular gauge (storage widget, Monitor). Starts at 12 o'clock, clockwise, with a gradient
 * arc and a soft glow; it sweeps in from empty when it appears.
 */
export function Ring({ percent, label, size = 64, thickness = 7, children, color, className }: RingProps) {
  const value = clampPercent(percent);
  const radius = (size - thickness) / 2;
  const circumference = 2 * Math.PI * radius;
  const gradient = useId();
  return (
    <div
      className={cx(styles.ring, styles[usageLevel(value)], className)}
      style={{ width: size, height: size, "--circumference": circumference } as CSSProperties}
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(value)}
    >
      <svg viewBox={`0 0 ${size} ${size}`} width={size} height={size} aria-hidden="true" style={color ? ({ "--c": color } as CSSProperties) : undefined}>
        <defs>
          {/* Lighter where the arc starts, full colour where it ends. */}
          <linearGradient id={gradient} x1="1" y1="0" x2="0" y2="1">
            <stop offset="0%" className={styles.ringStopLight} />
            <stop offset="100%" className={styles.ringStop} />
          </linearGradient>
        </defs>
        <circle className={styles.ringTrack} cx={size / 2} cy={size / 2} r={radius} strokeWidth={thickness} />
        <circle
          className={styles.ringFill}
          cx={size / 2}
          cy={size / 2}
          r={radius}
          strokeWidth={thickness}
          strokeDasharray={circumference}
          strokeDashoffset={circumference * (1 - value / 100)}
          stroke={`url(#${gradient})`}
        />
      </svg>
      {children !== undefined && <span className={styles.ringLabel}>{children}</span>}
    </div>
  );
}
