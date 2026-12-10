import { Check } from "lucide-react";
import { ContextMenu, DropdownMenu } from "radix-ui";
import type { ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./Menu.module.css";

/** One entry of a menu. A `separator` draws a line; `danger` paints the item red. */
export type MenuItem =
  | { kind?: "item"; label: string; icon?: ReactNode; shortcut?: string; danger?: boolean; disabled?: boolean; checked?: boolean; onSelect: () => void }
  | { kind: "separator" };

type Parts = typeof DropdownMenu | typeof ContextMenu;

function Items({ parts, items }: { parts: Parts; items: MenuItem[] }) {
  return items.map((item, index) => {
    if (item.kind === "separator") {
      // oxlint-disable-next-line react/no-array-index-key -- separators have no identity
      return <parts.Separator key={`sep-${index}`} className={styles.separator} />;
    }
    const body = (
      <>
        <span className={styles.check}>{item.checked && <Check aria-hidden="true" />}</span>
        {item.icon && <span className={styles.icon}>{item.icon}</span>}
        <span className={styles.label}>{item.label}</span>
        {item.shortcut && <kbd className={styles.shortcut}>{item.shortcut}</kbd>}
      </>
    );
    const common = { className: cx(styles.item, item.danger && styles.danger), disabled: item.disabled, onSelect: item.onSelect };
    // An item with `checked` set is a checkbox item, so screen readers announce its state.
    return item.checked === undefined ? (
      <parts.Item key={item.label} {...common}>{body}</parts.Item>
    ) : (
      <parts.CheckboxItem key={item.label} {...common} checked={item.checked}>{body}</parts.CheckboxItem>
    );
  });
}

export type MenuProps = {
  /** The element that opens the menu on click; must accept a ref (a button). */
  trigger: ReactNode;
  items: MenuItem[];
  align?: "start" | "center" | "end";
  side?: "top" | "bottom" | "left" | "right";
};

/** Click menu (toolbar "more", Dock icons). Keyboard and focus handling come from Radix. */
export function Menu({ trigger, items, align = "start", side = "bottom" }: MenuProps) {
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger asChild>{trigger}</DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content className={cx(styles.menu, "material-thick")} align={align} side={side} sideOffset={6} collisionPadding={8}>
          <Items parts={DropdownMenu} items={items} />
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

export type ContextMenuAreaProps = { items: MenuItem[]; children: ReactNode };

/** Right-click (or long-press) menu over `children`. */
export function ContextMenuArea({ items, children }: ContextMenuAreaProps) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger asChild>{children}</ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content className={cx(styles.menu, "material-thick")} collisionPadding={8}>
          <Items parts={ContextMenu} items={items} />
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
