// Dropping a home screen icon into the handheld Dock while editing. The Dock marks itself
// `data-home-dock` and each of its icons `data-home-dock-item`; these helpers only read the page.
import { dropIndex } from "../../desktop/dock/dockDrop";

/** How far above the Dock a drop still counts, in px: the finger hides what is under it. */
const MARGIN = 24;

function dock(): HTMLElement | null {
  return document.querySelector<HTMLElement>("[data-home-dock]");
}

/** Where in the Dock a drop at (x, y) lands, or null when it misses the Dock. */
export function homeDockIndex(x: number, y: number): number | null {
  const nav = dock();
  if (!nav) return null;
  const r = nav.getBoundingClientRect();
  if (x < r.left || x > r.right || y < r.top - MARGIN || y > r.bottom) return null;
  const centres = [...nav.querySelectorAll<HTMLElement>("[data-home-dock-item]")].map((el) => {
    const box = el.getBoundingClientRect();
    return box.left + box.width / 2;
  });
  return dropIndex(centres, x);
}

/** Lights the Dock up while an icon is over it; `null` puts it out. Says whether it is over. */
export function hoverHomeDock(point: { x: number; y: number } | null): boolean {
  const over = point !== null && homeDockIndex(point.x, point.y) !== null;
  dock()?.toggleAttribute("data-drop", over);
  return over;
}

/** Whether a Dock icon let go at `y` was pulled up out of the Dock, onto the pages. */
export function leftHomeDock(y: number): boolean {
  const nav = dock();
  return nav !== null && y < nav.getBoundingClientRect().top - MARGIN;
}
