import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./Badge.module.css";

export type BadgeTone = "neutral" | "accent" | "success" | "warning" | "danger";

export type BadgeProps = {
  tone?: BadgeTone;
  /** Shows a coloured dot before the text (status pills: "Online", "Up to date"). */
  dot?: boolean;
  children: ReactNode;
  className?: string;
};

/** Small tinted badge for statuses and counts. */
export function Badge({ tone = "neutral", dot, children, className }: BadgeProps) {
  return (
    <span className={cx(styles.badge, styles[tone], className)}>
      {dot && <span className={styles.dot} aria-hidden="true" />}
      {children}
    </span>
  );
}
