// Dropping an app icon dragged from elsewhere (desktop, launcher) into the Dock. The Dock marks
// itself `data-dock` and each kept icon `data-dock-kept`; these helpers only read the page.
import { putInDock } from "./dockStore";

/** How far outside the Dock a drop still counts, in px: it is a small target for a finger. */
const MARGIN = 24;

/** Index among icons whose horizontal centres are `centres` where a drop at `x` goes. */
export function dropIndex(centres: readonly number[], x: number): number {
  const index = centres.findIndex((centre) => x < centre);
  return index === -1 ? centres.length : index;
}

function dock(): HTMLElement | null {
  return document.querySelector<HTMLElement>("[data-dock]");
}

/** Where among the kept apps a drop at (x, y) lands, or null when it misses the Dock. */
export function dockDropIndex(x: number, y: number): number | null {
  const nav = dock();
  if (!nav) return null;
  const r = nav.getBoundingClientRect();
  if (x < r.left - MARGIN || x > r.right + MARGIN || y < r.top - MARGIN || y > r.bottom + MARGIN) return null;
  const centres = [...nav.querySelectorAll<HTMLElement>("[data-dock-kept]")].map((el) => {
    const box = el.getBoundingClientRect();
    return box.left + box.width / 2;
  });
  return dropIndex(centres, x);
}

/** Lights the Dock up while a drag is over it; `null` puts it out. */
export function hoverDock(point: { x: number; y: number } | null): boolean {
  const over = point !== null && dockDropIndex(point.x, point.y) !== null;
  dock()?.toggleAttribute("data-drop", over);
  return over;
}

/** Keeps `id` in the Dock when (x, y) is over it; says whether it was. */
export function dropOnDock(id: string, x: number, y: number): boolean {
  const index = dockDropIndex(x, y);
  hoverDock(null);
  if (index === null) return false;
  putInDock(id, index);
  return true;
}
