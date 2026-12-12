import type { CSSProperties, ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./Section.module.css";

export type SectionProps = {
  /** Optional heading over the block. */
  title?: ReactNode;
  /** Stable navigation target within a panel. */
  anchor?: string;
  /** Link-style action at the right of the heading ("See all"). */
  action?: ReactNode;
  /** grid = responsive card grid; stack = vertical list of cards. */
  layout?: "stack" | "grid";
  /** Minimum card width for the grid layout, in px. */
  minItemWidth?: number;
  children: ReactNode;
  /** false drops the side and bottom padding, for a section inside an already padded box. */
  inset?: boolean;
  className?: string;
};

/** Padded block of a content panel that lays its children out as a stack or a card grid. */
export function Section({ title, anchor, action, layout = "stack", minItemWidth = 220, inset = true, children, className }: SectionProps) {
  return (
    <section data-anchor={anchor} className={cx(inset && styles.section, className)}>
      {(title || action) && (
        <div className={styles.head}>
          {title && <h3 className={styles.title}>{title}</h3>}
          {action}
        </div>
      )}
      <div className={styles[layout]} style={layout === "grid" ? { "--min": `${minItemWidth}px` } as CSSProperties : undefined}>
        {children}
      </div>
    </section>
  );
}
