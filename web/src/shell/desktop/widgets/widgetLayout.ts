// Where each desktop widget sits. By default they form a column at the top right; the user
// can drag any of them anywhere, and the spot is saved with the rest of the desktop layout.
import type { Point } from "../layoutStore";

export type WidgetId = "widget:storage" | "widget:system" | "widget:network" | "widget:uptime";
export type Size = { w: number; h: number };

const SMALL: Size = { w: 168, h: 168 };
const WIDE: Size = { w: 352, h: 168 };
const GAP = 16;
/** Distance from the screen edges; a multiple of SNAP so defaults sit on the grid. */
const EDGE = 24;
/** Widgets snap to this grid when dropped, so they line up. */
const SNAP = 8;

export const WIDGETS: readonly { id: WidgetId; size: Size }[] = [
  { id: "widget:storage", size: SMALL },
  { id: "widget:system", size: SMALL },
  { id: "widget:network", size: WIDE },
  { id: "widget:uptime", size: SMALL },
];

/** The default column: two squares, the wide network card, then uptime, against the right edge. */
export function defaultSpot(id: WidgetId, width: number): Point {
  const left = Math.floor((width - EDGE - WIDE.w) / SNAP) * SNAP;
  const row = (n: number) => EDGE + n * (SMALL.h + GAP);
  switch (id) {
    case "widget:storage": return { x: left, y: row(0) };
    case "widget:system": return { x: left + SMALL.w + GAP, y: row(0) };
    case "widget:network": return { x: left, y: row(1) };
    case "widget:uptime": return { x: left, y: row(2) };
  }
}

/** Keeps a widget whole inside the workspace (which already ends above the Dock), snapped to the grid. */
export function fit(point: Point, size: Size, width: number, height: number): Point {
  const snap = (v: number) => Math.round(v / SNAP) * SNAP;
  const clamp = (v: number, max: number) => Math.min(Math.max(v, 8), Math.max(8, max));
  return { x: clamp(snap(point.x), width - size.w - 8), y: clamp(snap(point.y), height - size.h - 8) };
}

/** Every widget's spot: the saved one fitted to this screen, or the default. */
export function widgetSpots(saved: ReadonlyMap<string, Point>, width: number, height: number) {
  return WIDGETS.map(({ id, size }) => ({ id, size, spot: fit(saved.get(id) ?? defaultSpot(id, width), size, width, height) }));
}
