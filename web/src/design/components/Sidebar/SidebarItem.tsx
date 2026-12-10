import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import { ContextMenuArea, type MenuItem } from "../Menu/Menu";
import styles from "./Sidebar.module.css";

export type SidebarItemProps = {
  label: string;
  /** Leading visual, normally an AppIcon of size 28 (desktop) or 30 (touch). */
  icon?: ReactNode;
  selected?: boolean;
  /** Count or status shown on the right. */
  trailing?: ReactNode;
  /**
   * Shown but not available (an unmounted disk). It stays focusable so screen readers can still
   * find it and read why, but it is announced as unavailable and does nothing when activated.
   */
  disabled?: boolean;
  onSelect: () => void;
  /** Right-click / long-press menu of the item (remove, reorder...). */
  menu?: MenuItem[];
};

/** One entry of a SidebarSection. The selected one gets the accent tint. */
export function SidebarItem({ label, icon, selected, trailing, disabled, onSelect, menu }: SidebarItemProps) {
  const button = (
      <button
        type="button"
        className={cx(styles.item, selected && styles.selected, "sq")}
        aria-current={selected ? "page" : undefined}
        aria-disabled={disabled || undefined}
        onClick={disabled ? undefined : onSelect}
      >
        {icon}
        <span className={styles.itemLabel}>{label}</span>
        {trailing !== undefined && <span className={styles.trailing}>{trailing}</span>}
      </button>
  );
  return <li>{menu ? <ContextMenuArea items={menu}>{button}</ContextMenuArea> : button}</li>;
}
