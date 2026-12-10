import { type ReactNode, useEffect, useRef } from "react";
import { cx } from "../../lib/cx";
import styles from "./Sheet.module.css";

export type SheetNavItem<T extends string = string> = { value: T; label: string; icon?: ReactNode };

export type SheetNavProps<T extends string = string> = {
  /** Accessible name of the list. */
  label: string;
  items: readonly SheetNavItem<T>[];
  value: T;
  onChange: (value: T) => void;
};

/** The sheet's sections: a column on wide screens, a strip that scrolls sideways on phones. */
export function SheetNav<T extends string>({ label, items, value, onChange }: SheetNavProps<T>) {
  const nav = useRef<HTMLElement>(null);
  // On a phone the strip may start scrolled away from the section the sheet opened at.
  useEffect(() => {
    nav.current?.querySelector(`[data-value="${CSS.escape(value)}"]`)?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [value]);
  return (
    <nav ref={nav} className={styles.nav} aria-label={label}>
      <ul className={styles.navList}>
        {items.map((item) => (
          <li key={item.value}>
            <button
              type="button"
              data-value={item.value}
              className={cx(styles.navItem, item.value === value && styles.navCurrent)}
              aria-current={item.value === value ? "page" : undefined}
              onClick={() => onChange(item.value)}
            >
              {item.icon && <span className={styles.navIcon}>{item.icon}</span>}
              <span>{item.label}</span>
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}
