import { Check } from "../../icons";
import { ContextMenu, DropdownMenu } from "radix-ui";
import { type CSSProperties, type KeyboardEvent, type MouseEvent, type ReactNode, useRef, useState } from "react";
import { cx } from "../../lib/cx";
import { holdToOpen } from "../../lib/holdToOpen";
import { MENU_PADDING, type MenuPlacement, fitMenu, placementOf, pointerPlacement } from "../../lib/menuPlacement";
import { Tooltip, type TooltipProps } from "../Tooltip/Tooltip";
import styles from "./Menu.module.css";

/**
 * One entry of a menu. A `separator` draws a line; `danger` paints the item red; `keepOpen`
 * leaves the menu open after the item is chosen (ticking several checkboxes in a row).
 */
export type MenuItem =
  | { kind?: "item"; label: string; icon?: ReactNode; shortcut?: string; danger?: boolean; disabled?: boolean; checked?: boolean; keepOpen?: boolean; onSelect: () => void }
  | { kind: "separator" };

type Parts = typeof DropdownMenu | typeof ContextMenu;

/** Size of the visible screen: the visual viewport leaves out browser bars and the keyboard. */
function visibleView(): { width: number; height: number } {
  const vv = window.visualViewport;
  return { width: vv?.width ?? window.innerWidth, height: vv?.height ?? window.innerHeight };
}

/** Full height of an open menu's items, even while its CSS caps it and it scrolls. */
function menuHeight(menu: HTMLElement): number {
  const body = menu.firstElementChild;
  const padding = 8;
  return (body?.scrollHeight ?? menu.scrollHeight) + padding + menu.offsetHeight - menu.clientHeight;
}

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
  const [beside, setBeside] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  // Measured as the menu mounts. Too tall for the room above and below its button, it opens
  // beside it instead, where it can slide over the whole height of the screen; only a menu
  // taller than that scrolls.
  const measure = (menu: HTMLDivElement | null) => {
    const box = button.current?.getBoundingClientRect();
    if (menu && box) setBeside(menuHeight(menu) > Math.max(box.top, visibleView().height - box.bottom) - MENU_PADDING);
  };
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger asChild ref={button}>{trigger}</DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content ref={measure} className={cx(styles.menu, "material-thick")} align={beside ? "start" : align} side={beside ? "left" : side} sideOffset={6} collisionPadding={MENU_PADDING}>
          <div className={styles.body}>
            <Items parts={DropdownMenu} items={items} />
          </div>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

export type ContextMenuAreaProps = {
  /** Keeps the hint outside scrollable containers, on the same trigger as the menu. */
  tooltip?: Omit<TooltipProps, "children">;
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
export function ContextMenuArea({ items, children, disabled = false, tooltip }: ContextMenuAreaProps) {
  const [placement, setPlacement] = useState<MenuPlacement>(() => pointerPlacement(0, 0));
  const [open, setOpen] = useState(false);
  // Fit before scrolling: as the menu mounts it is measured and may move to where it is whole.
  const measure = (menu: HTMLDivElement | null) => {
    if (menu) setPlacement((now) => fitMenu(now, { width: menu.offsetWidth, height: menuHeight(menu) }, visibleView()));
  };
  const trigger = (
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
  );
  return (
    <ContextMenu.Root onOpenChange={setOpen}>
      {tooltip ? <Tooltip {...tooltip}>{trigger}</Tooltip> : trigger}
      <ContextMenu.Portal>
        <ContextMenu.Content ref={measure} className={cx(styles.menu, "material-thick")} side={placement.side} align={placement.align} sideOffset={2 + (placement.offset ?? 0)} collisionPadding={MENU_PADDING} data-touch={placement.side !== "right" || undefined}>
          <div className={styles.body}>
            <Items parts={ContextMenu} items={items} />
          </div>
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
