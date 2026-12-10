import type { IconComponent } from "../../icons";
import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./EmptyState.module.css";

export type EmptyStateProps = {
  icon: IconComponent;
  title: string;
  description?: string;
  /** Buttons that get the user out of the empty state. */
  actions?: ReactNode;
  className?: string;
};

/** Centred message for empty folders, failed loads and missing results. */
export function EmptyState({ icon: Icon, title, description, actions, className }: EmptyStateProps) {
  return (
    <div className={cx(styles.empty, className)}>
      <Icon className={styles.icon} strokeWidth={1.6} aria-hidden="true" />
      <p className={styles.title}>{title}</p>
      {description && <p className={styles.description}>{description}</p>}
      {actions && <div className={styles.actions}>{actions}</div>}
    </div>
  );
}
