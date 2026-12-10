import type { Bounds } from "../wm/geometry";
import { type SnapZone, zoneRect } from "../wm/snap";
import styles from "./Desktop.module.css";

/** Translucent rounded box showing where the dragged window will land. */
export function SnapPreview({ zone, bounds }: { zone: SnapZone | null; bounds: Bounds }) {
  if (!zone) return null;
  const { x, y, w, h } = zoneRect(zone, bounds);
  return (
    <div
      className={`${styles.snapPreview} sq`}
      style={{ transform: `translate(${x}px, ${y}px)`, width: w, height: h }}
      aria-hidden="true"
    />
  );
}
