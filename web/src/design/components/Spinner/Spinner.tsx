import { cx } from "../../lib/cx";
import styles from "./Spinner.module.css";

/** Indeterminate activity indicator. `label` is read by screen readers. */
export function Spinner({ label, size = 20, className }: { label: string; size?: number; className?: string }) {
  return (
    <span role="status" className={cx(styles.spinner, className)} style={{ width: size, height: size }}>
      <span className="sr-only">{label}</span>
    </span>
  );
}
