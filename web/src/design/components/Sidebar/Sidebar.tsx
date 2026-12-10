import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./Sidebar.module.css";

export type SidebarProps = {
  /** Accessible name of the navigation ("Locations", "Settings"). */
  label: string;
  /** Optional search field or header above the sections. */
  header?: ReactNode;
  /** Pinned to the bottom (disk usage card, account). */
  footer?: ReactNode;
  children: ReactNode;
  className?: string;
};

/** Vertical navigation column of a SplitView. Children are SidebarSection elements. */
export function Sidebar({ label, header, footer, children, className }: SidebarProps) {
  return (
    <nav aria-label={label} className={cx(styles.sidebar, className)}>
      {header && <div className={styles.header}>{header}</div>}
      <div className={styles.scroll}>{children}</div>
      {footer && <div className={styles.footer}>{footer}</div>}
    </nav>
  );
}

/** A titled group of items; the title is optional for the first group. */
export function SidebarSection({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className={styles.section}>
      {title && <h3 className={styles.sectionTitle}>{title}</h3>}
      <ul className={styles.items}>{children}</ul>
    </section>
  );
}
