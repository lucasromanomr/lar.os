import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./PageHeader.module.css";

export type PageHeaderProps = {
  /** Small grey line above the title (section name, breadcrumb). */
  eyebrow?: ReactNode;
  title: ReactNode;
  /** Grey line under the title ("7 folders"). */
  subtitle?: ReactNode;
  /** Leading control, such as the sidebar toggle or a back button. */
  leading?: ReactNode;
  /** Buttons on the right. */
  actions?: ReactNode;
  className?: string;
};

/**
 * Large bold title at the top of a content panel, with optional actions on the right.
 * Without any text (a detail page that brings its own banner) it shrinks to a slim toolbar.
 */
export function PageHeader({ eyebrow, title, subtitle, leading, actions, className }: PageHeaderProps) {
  const bare = !eyebrow && !title && !subtitle;
  return (
    <header className={cx(styles.header, bare && styles.bare, className)}>
      {leading && <div className={styles.leading}>{leading}</div>}
      <div className={styles.text}>
        {eyebrow && <p className={styles.eyebrow}>{eyebrow}</p>}
        {!bare && <h2 className={styles.title}>{title}</h2>}
        {subtitle && <p className={styles.subtitle}>{subtitle}</p>}
      </div>
      {actions && <div className={styles.actions}>{actions}</div>}
    </header>
  );
}
