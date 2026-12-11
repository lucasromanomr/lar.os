import { Check } from "../../icons";
import { ContextMenu, DropdownMenu } from "radix-ui";
import { type CSSProperties, type KeyboardEvent, type MouseEvent, type ReactNode, useState } from "react";
import { cx } from "../../lib/cx";
import { holdToOpen } from "../../lib/holdToOpen";
import { type MenuPlacement, placementOf, pointerPlacement } from "../../lib/menuPlacement";
import styles from "./Menu.module.css";

/**
 * One entry of a menu. A `separator` draws a line; `danger` paints the item red; `keepOpen`
 * leaves the menu open after the item is chosen (ticking several checkboxes in a row).
 */
export type MenuItem =
  | { kind?: "item"; label: string; icon?: ReactNode; shortcut?: string; danger?: boolean; disabled?: boolean; checked?: boolean; keepOpen?: boolean; onSelect: () => void }
  | { kind: "separator" };

type Parts = typeof DropdownMenu | typeof ContextMenu;

function Items({ parts, items }: { parts: Parts; items: MenuItem[] }) {
  // The check column only takes room in menus that have checkable items.
  const checkable = items.some((item) => item.kind !== "separator" && item.checked !== undefined);
  return items.map((item, index) => {
    if (item.kind === "separator") {
      // oxlint-disable-next-line react/no-array-index-key -- separators have no identity
      return <parts.Separator key={`sep-${index}`} className={styles.separator} />;
    }
    const body = (
      <>
        {checkable && <span className={styles.check}>{item.checked && <Check aria-hidden="true" />}</span>}
        {item.icon && <span className={styles.icon}>{item.icon}</span>}
        <span className={styles.label}>{item.label}</span>
        {item.shortcut && <kbd className={styles.shortcut}>{item.shortcut}</kbd>}
      </>
    );
    // `--i` staggers the items in as the menu opens.
    const onSelect = (event: Event) => {
      if (item.keepOpen) event.preventDefault();
      item.onSelect();
    };
    const common = { className: cx(styles.item, item.danger && styles.danger), disabled: item.disabled, onSelect, style: { "--i": index } as CSSProperties };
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
        <DropdownMenu.Content className={cx(styles.menu, "material-thick")} align={align} side={side} sideOffset={6} collisionPadding={12}>
          <div className={styles.body}>
            <Items parts={DropdownMenu} items={items} />
          </div>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

export type ContextMenuAreaProps = {
  items: MenuItem[];
  children: ReactNode;
  /** No menu at all (right-click and long press do nothing), e.g. while the area is being edited. */
  disabled?: boolean;
};

/**
 * Opens the menu from the keyboard (Shift+F10 or the Menu key) next to the focused element,
 * the same way in every browser: some never send `contextmenu` for these keys.
 */
function openFromKeyboard(event: KeyboardEvent<HTMLElement>): void {
  if (event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10")) return;
  event.preventDefault();
  const box = (event.target as HTMLElement).getBoundingClientRect();
  const at = { clientX: box.left + Math.min(24, box.width / 2), clientY: box.top + box.height / 2 };
  event.target.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, ...at }));
}

/**
 * Right-click, touch-hold (also on draggable children, see `holdToOpen`) or Shift+F10 menu over
 * `children`. A mouse menu opens at the pointer; a held finger puts it above or below what was
 * pressed (see `menuPlacement`), which lifts slightly while the menu is open.
 */
export function ContextMenuArea({ items, children, disabled = false }: ContextMenuAreaProps) {
  const [placement, setPlacement] = useState<MenuPlacement>(() => pointerPlacement(0, 0));
  const [open, setOpen] = useState(false);
  return (
    <ContextMenu.Root onOpenChange={setOpen}>
      <ContextMenu.Trigger
        asChild
        disabled={disabled}
        data-menu-area=""
        data-menu-lifted={(open && placement.lift) || undefined}
        onContextMenu={(event: MouseEvent) => setPlacement(placementOf(event.nativeEvent))}
        onKeyDown={openFromKeyboard}
        onPointerDownCapture={disabled ? undefined : holdToOpen}
      >
        {children}
      </ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content className={cx(styles.menu, "material-thick")} side={placement.side} align={placement.align} sideOffset={2} collisionPadding={12} data-touch={placement.side !== "right" || undefined}>
          <div className={styles.body}>
            <Items parts={ContextMenu} items={items} />
          </div>
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
