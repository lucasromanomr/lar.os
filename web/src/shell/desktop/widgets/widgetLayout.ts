// Where each desktop widget sits. By default they form a column at the top right. The user
// can drag them, and a drop lands on an invisible grid (like table cells): half a small
// widget plus half a gap, so small and wide widgets line up in rows and columns. A widget
// takes the nearest free spot that leaves room for the rest of the desktop.
import type { HomeWidget, WidgetSize } from "../../handheld/home/widgetModel";
import type { Rect } from "../../wm/geometry";
import { ORIGIN } from "../icons/grid";
import type { Point } from "../layoutStore";

/** `widget:<id>` of a widget in the desktop's list. */
export type WidgetId = string;
export type Size = { w: number; h: number };
export type Placed = { id: WidgetId; size: Size };
export type WidgetSpot = Placed & { spot: Point };

const SMALL: Size = { w: 168, h: 168 };
const GAP = 16;
const WIDE: Size = { w: 352, h: 168 };
const LARGE: Size = { w: 352, h: 352 };
const SIZES: Record<WidgetSize, Size> = { small: SMALL, wide: WIDE, large: LARGE };
/** Distance from the right edge. The top starts below the server pill, like the icon grid. */
const EDGE = 24;
/** One grid step: two steps hold a small widget and the gap after it. */
export const STEP = (SMALL.w + GAP) / 2;

/** The block a widget takes on the desktop. */
export const placedOf = (widget: HomeWidget): Placed => ({ id: `widget:${widget.id}`, size: SIZES[widget.size] });

/** Left edge of the default column; the grid's columns are counted from it. */
const columnLeft = (width: number) => width - EDGE - WIDE.w;

/**
 * The default column: two squares, the wide network card, then uptime, against the right edge.
 * A widget added later starts at the top of the column and takes the nearest free cell.
 */
export function defaultSpot(id: WidgetId, width: number): Point {
  const left = columnLeft(width);
  const row = (n: number) => ORIGIN.y + n * (SMALL.h + GAP);
  switch (id) {
    case "widget:storage": return { x: left, y: row(0) };
    case "widget:system": return { x: left + SMALL.w + GAP, y: row(0) };
    case "widget:network": return { x: left, y: row(1) };
    case "widget:uptime": return { x: left, y: row(2) };
    default: return { x: left, y: row(0) };
  }
}

const overlaps = (a: Rect, b: Rect) => a.x < b.x + b.w + GAP / 2 && b.x < a.x + a.w + GAP / 2 && a.y < b.y + b.h + GAP / 2 && b.y < a.y + a.h + GAP / 2;

/** Every grid spot where a widget of `size` fits whole inside the workspace. */
export function gridSpots(size: Size, width: number, height: number): Point[] {
  const originX = ((columnLeft(width) % STEP) + STEP) % STEP;
  const spots: Point[] = [];
  for (let y = ORIGIN.y; y + size.h <= height - 8; y += STEP) {
    for (let x = originX; x + size.w <= width - 8; x += STEP) if (x >= 8) spots.push({ x, y });
  }
  return spots;
}

/** The grid spot nearest `point` that leaves room for the other items, or null when full. */
function snap(point: Point, size: Size, others: readonly Rect[], width: number, height: number): Point | null {
  let best: Point | null = null;
  let bestDistance = Infinity;
  for (const spot of gridSpots(size, width, height)) {
    if (others.some((other) => overlaps({ ...spot, ...size }, other))) continue;
    const distance = Math.hypot(spot.x - point.x, spot.y - point.y);
    if (distance < bestDistance) {
      best = spot;
      bestDistance = distance;
    }
  }
  return best;
}

/** Places the widgets that fit at their saved (or default) spots, keeping the add tile clear. */
export function widgetSpots(widgets: readonly Placed[], saved: ReadonlyMap<string, Point>, width: number, height: number, blocked: readonly Rect[] = []): WidgetSpot[] {
  const taken = [...blocked];
  const placed: WidgetSpot[] = [];
  for (const { id, size } of widgets) {
    const spot = snap(saved.get(id) ?? defaultSpot(id, width), size, taken, width, height);
    if (!spot) continue;
    taken.push({ ...spot, ...size });
    placed.push({ id, size, spot });
  }
  return placed;
}

/** Where `id` can land, keeping the other widgets and the current icon cells clear. */
export function dropSpot(id: WidgetId, point: Point, spots: readonly WidgetSpot[], width: number, height: number, icons: readonly Rect[] = []): Point | null {
  const self = spots.find((s) => s.id === id);
  if (!self) return null;
  const others = spots.filter((s) => s.id !== id).map(({ spot, size }) => ({ ...spot, ...size }));
  return snap(point, self.size, [...icons, ...others], width, height) ?? self.spot;
}
