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
    return y > view.height / 2
      ? { x, y: y - MENU_GAP * 3, side: "top", align: "center", lift: false }
      : { x, y: y + MENU_GAP * 3, side: "bottom", align: "center", lift: false };
  }
  const centre = box.left + box.width / 2;
  const below = view.height - (box.top + box.height);
  return below >= box.top
    ? { x: centre, y: box.top + box.height + MENU_GAP, side: "bottom", align: "center", lift: true }
    : { x: centre, y: box.top - MENU_GAP, side: "top", align: "center", lift: true };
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
