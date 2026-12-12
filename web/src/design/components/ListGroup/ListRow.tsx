import { ChevronRight } from "../../icons";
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

/**
 * One row of a ListGroup: icon, title with optional subtitle, and a trailing slot.
 * With `onClick`, the title area is a button stretched over the whole row, and the trailing slot
 * sits above it as a sibling, so a toggle or button there never triggers the row as well.
 */
export function ListRow({ leading, title, subtitle, trailing, onClick, selected }: ListRowProps) {
  const label = (
    <>
      {leading && <span className={styles.leading}>{leading}</span>}
      <span className={styles.text}>
        <span className={styles.rowTitle}>{title}</span>
        {subtitle && <span className={styles.subtitle}>{subtitle}</span>}
      </span>
    </>
  );
  return (
    <li className={cx(styles.row, selected && styles.selected)}>
      <div className={styles.inner}>
        {onClick ? (
          <button type="button" className={styles.main} onClick={onClick}>
            {label}
          </button>
        ) : (
          label
        )}
        {(trailing !== undefined || onClick) && (
          <span className={styles.end}>
            {trailing !== undefined && <span className={styles.trailing}>{trailing}</span>}
            {onClick && <ChevronRight className={styles.chevron} aria-hidden="true" />}
          </span>
        )}
      </div>
    </li>
  );
}
