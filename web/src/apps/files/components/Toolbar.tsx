import type { ReactNode } from "react";
import styles from "./Toolbar.module.css";

export type ToolbarProps = {
  /** Sidebar toggle and back/forward. */
  leading: ReactNode;
  title: ReactNode;
  subtitle?: ReactNode;
  /** Controls on the right. */
  actions?: ReactNode;
  /** A second row, used for search on narrow windows. */
  below?: ReactNode;
};

/** The bar at the top of the content panel, like a Finder window toolbar. */
export function Toolbar({ leading, title, subtitle, actions, below }: ToolbarProps) {
  return (
    <header className={styles.toolbar}>
      <div className={styles.row}>
        <div className={styles.leading}>{leading}</div>
        <div className={styles.titles}>
          {title}
          {subtitle && <p className={styles.subtitle} role="status" aria-atomic="true">{subtitle}</p>}
        </div>
        {actions && <div className={styles.actions}>{actions}</div>}
      </div>
      {below && <div className={styles.below}>{below}</div>}
    </header>
  );
}
