import { ChevronRight } from "lucide-react";
import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./ListGroup.module.css";

export type ListRowProps = {
  /** Leading visual, usually a small AppIcon. */
  leading?: ReactNode;
  title: ReactNode;
  subtitle?: ReactNode;
  /** Value text, button, toggle or anything shown on the right. */
  trailing?: ReactNode;
  /** Makes the whole row a button and shows a chevron. */
  onClick?: () => void;
  /** Highlights the row (selected file, current network). */
  selected?: boolean;
};

/** One row of a ListGroup: icon, title with optional subtitle, and a trailing slot. */
export function ListRow({ leading, title, subtitle, trailing, onClick, selected }: ListRowProps) {
  const body = (
    <>
      {leading && <span className={styles.leading}>{leading}</span>}
      <span className={styles.text}>
        <span className={styles.rowTitle}>{title}</span>
        {subtitle && <span className={styles.subtitle}>{subtitle}</span>}
      </span>
      {trailing !== undefined && <span className={styles.trailing}>{trailing}</span>}
      {onClick && <ChevronRight className={styles.chevron} aria-hidden="true" />}
    </>
  );
  return (
    <li className={cx(styles.row, selected && styles.selected)}>
      {onClick ? (
        <button type="button" className={styles.inner} onClick={onClick}>
          {body}
        </button>
      ) : (
        <div className={styles.inner}>{body}</div>
      )}
    </li>
  );
}
