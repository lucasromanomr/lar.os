// Rectangle maths for the desktop window manager. Pure functions, no DOM: the desktop measures
// its workspace and passes the size in as `bounds`.

export type Rect = { x: number; y: number; w: number; h: number };
export type Bounds = { width: number; height: number };
export type Size = { w: number; h: number };
export type Edge = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";

/** Smallest window when an app does not ask for more. */
export const MIN_SIZE: Size = { w: 360, h: 240 };
/** Height of the title bar: the part that must stay reachable to drag the window back. */
export const TITLE_H = 52;
/** Horizontal pixels of a window that always stay on screen. */
export const KEEP_VISIBLE = 120;
const CASCADE = 28;

/** Keeps the window at least `min` big, no bigger than the workspace, and grabbable. */
export function clampRect(rect: Rect, bounds: Bounds, min: Size = MIN_SIZE): Rect {
  const w = Math.max(Math.min(rect.w, bounds.width), Math.min(min.w, bounds.width));
  const h = Math.max(Math.min(rect.h, bounds.height), Math.min(min.h, bounds.height));
  const x = Math.min(Math.max(rect.x, KEEP_VISIBLE - w), bounds.width - KEEP_VISIBLE);
  const y = Math.min(Math.max(rect.y, 0), Math.max(0, bounds.height - TITLE_H));
  return { x: Math.round(x), y: Math.round(y), w: Math.round(w), h: Math.round(h) };
}

/** First position of a window: its preferred size, centred, cascading for each open window. */
export function defaultRect(index: number, bounds: Bounds, preferred: Size): Rect {
  const w = Math.min(preferred.w, Math.round(bounds.width * 0.9));
  const h = Math.min(preferred.h, Math.round(bounds.height * 0.9));
  const offset = (index % 6) * CASCADE;
  return clampRect({ x: (bounds.width - w) / 2 + offset, y: (bounds.height - h) / 3 + offset, w, h }, bounds);
}

/** New rectangle while dragging `edge` by (dx, dy); the opposite edge stays where it was. */
export function resizeRect(start: Rect, edge: Edge, dx: number, dy: number, min: Size = MIN_SIZE): Rect {
  let { x, y, w, h } = start;
  if (edge.includes("e")) w = Math.max(min.w, start.w + dx);
  if (edge.includes("s")) h = Math.max(min.h, start.h + dy);
  if (edge.includes("w")) {
    w = Math.max(min.w, start.w - dx);
    x = start.x + start.w - w;
  }
  if (edge.includes("n")) {
    h = Math.max(min.h, start.h - dy);
    y = start.y + start.h - h;
  }
  return { x, y, w, h };
}

export function sameRect(a: Rect, b: Rect): boolean {
  return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
}
