import type { CSSProperties } from "react";
import { cx } from "../../lib/cx";
import styles from "./Skeleton.module.css";

export type SkeletonProps = {
  /** line = text bar, circle = avatar/ring, block = card or tile (squircle; set `--sq-r` for its radius). */
  shape?: "line" | "circle" | "block";
  width?: number | string;
  height?: number | string;
  className?: string;
};

/**
 * A grey placeholder shaped like what is loading, with a slow sheen that stops when motion is
 * off. Decorative: the region that loads carries `role="status"` and the "Loading" label.
 */
export function Skeleton({ shape = "line", width, height, className }: SkeletonProps) {
  return (
    <span
      aria-hidden="true"
      className={cx(styles.skeleton, styles[shape], shape === "block" && "sq", className)}
      style={{ width, height } as CSSProperties}
    />
  );
}
