import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./ListGroup.module.css";

export type ListGroupProps = {
  /** Bold heading inside the card, above the rows. */
  title?: ReactNode;
  /** Stable navigation target within a panel. */
  anchor?: string;
  /** Small grey text under the rows. */
  footer?: ReactNode;
  children: ReactNode;
  className?: string;
};

/**
 * A card of rows separated by hairlines: the grouped list used by settings, details panels and
 * the iPhone layout. Children are ListRow elements.
 */
export function ListGroup({ title, anchor, footer, children, className }: ListGroupProps) {
  return (
    <section data-anchor={anchor} className={cx(styles.group, "sq", className)}>
      {title && <h3 className={styles.title}>{title}</h3>}
      <ul className={styles.rows}>{children}</ul>
      {footer && <p className={styles.footer}>{footer}</p>}
    </section>
  );
}
