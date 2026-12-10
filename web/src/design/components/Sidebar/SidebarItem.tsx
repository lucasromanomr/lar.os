import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./Sidebar.module.css";

export type SidebarItemProps = {
  label: string;
  /** Leading visual, normally an AppIcon of size 28 (desktop) or 30 (touch). */
  icon?: ReactNode;
  selected?: boolean;
  /** Count or status shown on the right. */
  trailing?: ReactNode;
  onSelect: () => void;
};

/** One entry of a SidebarSection. The selected one gets the accent tint. */
export function SidebarItem({ label, icon, selected, trailing, onSelect }: SidebarItemProps) {
  return (
    <li>
      <button
        type="button"
        className={cx(styles.item, selected && styles.selected, "sq")}
        aria-current={selected ? "page" : undefined}
        onClick={onSelect}
      >
        {icon}
        <span className={styles.itemLabel}>{label}</span>
        {trailing !== undefined && <span className={styles.trailing}>{trailing}</span>}
      </button>
    </li>
  );
}
