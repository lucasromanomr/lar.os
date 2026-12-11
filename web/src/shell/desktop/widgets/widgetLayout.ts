// Where each desktop widget sits. By default they form a column at the top right. The user
// can drag them, and a drop lands on an invisible grid (like table cells): half a small
// widget plus half a gap, so small and wide widgets line up in rows and columns. A widget
// never lands on another; it takes the nearest free spot instead.
import type { HomeWidget, WidgetSize } from "../../handheld/home/widgetModel";
import type { Point } from "../layoutStore";

/** `widget:<id>` of a widget in the desktop's list. */
export type WidgetId = string;
export type Size = { w: number; h: number };
export type Placed = { id: WidgetId; size: Size };

const SMALL: Size = { w: 168, h: 168 };
const GAP = 16;
const WIDE: Size = { w: 352, h: 168 };
const LARGE: Size = { w: 352, h: 352 };
const SIZES: Record<WidgetSize, Size> = { small: SMALL, wide: WIDE, large: LARGE };
/** Distance from the screen edges. */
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
  const row = (n: number) => EDGE + n * (SMALL.h + GAP);
  switch (id) {
    case "widget:storage": return { x: left, y: row(0) };
    case "widget:system": return { x: left + SMALL.w + GAP, y: row(0) };
    case "widget:network": return { x: left, y: row(1) };
    case "widget:uptime": return { x: left, y: row(2) };
    default: return { x: left, y: row(0) };
  }
}

type Box = Point & Size;
const overlaps = (a: Box, b: Box) => a.x < b.x + b.w + GAP / 2 && b.x < a.x + a.w + GAP / 2 && a.y < b.y + b.h + GAP / 2 && b.y < a.y + a.h + GAP / 2;

/** Every grid spot where a widget of `size` fits whole inside the workspace. */
export function gridSpots(size: Size, width: number, height: number): Point[] {
  const originX = ((columnLeft(width) % STEP) + STEP) % STEP;
  const spots: Point[] = [];
  for (let y = EDGE; y + size.h <= height - 8; y += STEP) {
    for (let x = originX; x + size.w <= width - 8; x += STEP) if (x >= 8) spots.push({ x, y });
  }
  return spots;
}

/** The grid spot nearest `point` that does not touch `others`; the point itself when none is free. */
export function snap(point: Point, size: Size, others: readonly Box[], width: number, height: number): Point {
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
  return best ?? point;
}

/** Every widget's spot: the saved (or default) one snapped to the grid, in list order, never overlapping. */
export function widgetSpots(widgets: readonly Placed[], saved: ReadonlyMap<string, Point>, width: number, height: number) {
  const placed: (Box & { id: WidgetId; size: Size; spot: Point })[] = [];
  for (const { id, size } of widgets) {
    const spot = snap(saved.get(id) ?? defaultSpot(id, width), size, placed, width, height);
    placed.push({ id, size, spot, ...spot, ...size });
  }
  return placed.map(({ id, size, spot }) => ({ id, size, spot }));
}

/** Where `id` would land if dropped at `point`, with the other widgets where they are. */
export function dropSpot(id: WidgetId, point: Point, spots: ReturnType<typeof widgetSpots>, width: number, height: number): Point {
  const self = spots.find((s) => s.id === id);
  if (!self) return point;
  const others = spots.filter((s) => s.id !== id).map(({ spot, size }) => ({ ...spot, ...size }));
  return snap(point, self.size, others, width, height);
}
