import { cx } from "../../lib/cx";
import { Spinner } from "./Spinner";
import styles from "./LoadingView.module.css";

/**
 * The loading state of a whole page or pane: a spinner centred in the space the content will
 * take, so every app shows the same thing while it waits. Use `Spinner` alone inside buttons,
 * rows and other small spots.
 */
export function LoadingView({ label, className }: { label: string; className?: string }) {
  return (
    <div className={cx(styles.view, className)}>
      <Spinner label={label} size={24} />
    </div>
  );
}
