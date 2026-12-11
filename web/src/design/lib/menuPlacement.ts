// Where a context menu opened by a finger goes. A mouse menu opens at the pointer, to its
// right (macOS); a finger would cover that spot, so on touch the menu goes above or below what
// was pressed, centred on it, on the side with more room, like iOS. A press on something as
// tall as half the screen (a whole home screen) has no "below": the menu goes above or below
// the finger itself, towards the middle of the screen, where the thumb reaches it.

export type MenuPlacement = {
  /** The point the menu hangs from. */
  x: number;
  y: number;
  side: "right" | "top" | "bottom";
  align: "start" | "center";
  /** Whether the pressed element lifts while its menu is open. */
  lift: boolean;
  /** Extra distance along the side, in pixels; negative pulls a "right" menu back left (see `fitMenu`). */
  offset?: number;
  /** Edges of what the menu hangs above or below, when it hangs from something (see `fitMenu`). */
  anchor?: { top: number; bottom: number };
};

type Box = { left: number; top: number; width: number; height: number };

/** Space between the pressed element (or finger) and the menu. */
export const MENU_GAP = 10;

/** Placement for a mouse (or keyboard) menu at `point`. */
export function pointerPlacement(x: number, y: number): MenuPlacement {
  return { x, y, side: "right", align: "start", lift: false };
}

/** Placement for a menu opened by holding a finger at (`x`, `y`) on `box`, in a `view`-sized screen. */
export function touchPlacement(box: Box, x: number, y: number, view: { width: number; height: number }): MenuPlacement {
  if (box.height > view.height / 2) {
    const anchor = { top: y - MENU_GAP * 3, bottom: y + MENU_GAP * 3 };
    return y > view.height / 2
      ? { x, y: anchor.top, side: "top", align: "center", lift: false, anchor }
      : { x, y: anchor.bottom, side: "bottom", align: "center", lift: false, anchor };
  }
  const centre = box.left + box.width / 2;
  const anchor = { top: box.top - MENU_GAP, bottom: box.top + box.height + MENU_GAP };
  const below = view.height - (box.top + box.height);
  return below >= box.top
    ? { x: centre, y: anchor.bottom, side: "bottom", align: "center", lift: true, anchor }
    : { x: centre, y: anchor.top, side: "top", align: "center", lift: true, anchor };
}

/** Room left beside a menu moved next to its press (see `fitMenu`). */
const BESIDE_SLACK = 24;

/** Space menus keep from the edges of the visible screen (Radix `collisionPadding`). */
export const MENU_PADDING = 12;

/**
 * Makes a menu of `height` fit before it ever scrolls. A menu hanging above or below something
 * goes to whichever side holds it whole; when neither does, it opens beside the point it came
 * from instead (moved left as far as its width needs), so it can slide over the whole height of
 * the screen. Only a menu
 * taller than the screen itself is left to scroll (its CSS caps it to the room there is).
 */
export function fitMenu(placement: MenuPlacement, size: { width: number; height: number }, view: { width: number; height: number }): MenuPlacement {
  const { height } = size;
  const { anchor } = placement;
  if (!anchor) return placement;
  // Slack for the side offset and for a menu that grows a little once placed (its scrollbar
  // goes away), so Radix sees no overflow and does not flip it off the left edge.
  // Radix keeps the menu on the point it opened from, so moving it left is an offset, not a new x.
  const offset = Math.min(0, view.width - MENU_PADDING - size.width - BESIDE_SLACK - placement.x);
  // Already beside the press: only keep it inside as its measured width settles.
  if (placement.side === "right") return offset === (placement.offset ?? 0) ? placement : { ...placement, offset };
  const above = anchor.top - MENU_PADDING;
  const below = view.height - anchor.bottom - MENU_PADDING;
  const room = placement.side === "bottom" ? below : above;
  if (height <= room) return placement;
  if (height <= below) return { ...placement, y: anchor.bottom, side: "bottom" };
  if (height <= above) return { ...placement, y: anchor.top, side: "top" };
  // Beside the press, but never past the right edge: Radix would flip it off the left one.
  return { ...placement, offset, side: "right", align: "center" };
}

const placements = new WeakMap<Event, MenuPlacement>();

/** Remembers how the menu that `event` opens should be placed (set by the long press). */
export function placeMenu(event: Event, placement: MenuPlacement): void {
  placements.set(event, placement);
}

/** The placement a long press chose for `event`, or the pointer placement for any other right-click. */
export function placementOf(event: MouseEvent): MenuPlacement {
  return placements.get(event) ?? pointerPlacement(event.clientX, event.clientY);
}
