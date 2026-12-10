// Pure window geometry for the desktop: clamping, resizing, snap zones and Mission Control
// layout. No DOM here; coordinates are relative to the workspace (the area below the menu bar).

export type Rect = { x: number; y: number; w: number; h: number };
export type Point = { x: number; y: number };
export type Bounds = { width: number; height: number };
export type Edge = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";
/** Where a window can be snapped: fill, halves and quarters of the usable area. */
export type SnapZone = "fill" | "left" | "right" | "top-left" | "top-right" | "bottom-left" | "bottom-right";
export type MinSize = { w: number; h: number };

export const MIN_SIZE: MinSize = { w: 320, h: 220 };
/** Height of the draggable title area; it always stays reachable on screen. */
export const TITLE_H = 52;
/** Horizontal pixels of a window that always stay on screen, so it can be dragged back. */
export const KEEP_VISIBLE = 96;
/** Space between snapped windows and between them and the screen edges. */
export const SNAP_GAP = 8;
/** How close (px) the pointer must get to a screen edge to arm a snap. */
export const SNAP_EDGE = 8;

const SNAP_ZONES: readonly SnapZone[] = ["fill", "left", "right", "top-left", "top-right", "bottom-left", "bottom-right"];

export function isSnapZone(value: unknown): value is SnapZone {
  return typeof value === "string" && (SNAP_ZONES as readonly string[]).includes(value);
}

/** Keeps the title bar inside `area` and at least `KEEP_VISIBLE` px of the window on screen. */
export function clampRect(rect: Rect, area: Bounds, min: MinSize = MIN_SIZE): Rect {
  const w = Math.max(Math.min(rect.w, area.width), Math.min(min.w, area.width));
  const h = Math.max(Math.min(rect.h, area.height), Math.min(min.h, area.height));
  const x = Math.min(Math.max(rect.x, KEEP_VISIBLE - w), area.width - KEEP_VISIBLE);
  const y = Math.min(Math.max(rect.y, 0), Math.max(0, area.height - TITLE_H));
  return { x: Math.round(x), y: Math.round(y), w: Math.round(w), h: Math.round(h) };
}

/** New rectangle while dragging `edge` by (dx, dy); the opposite edge stays put. */
export function resizeRect(start: Rect, edge: Edge, dx: number, dy: number, min: MinSize = MIN_SIZE): Rect {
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

/**
 * The snap zone under the pointer while a window is dragged, or null.
 * `screen` is the whole workspace (pointer can reach its bottom, under the Dock);
 * the top edge is the menu bar, so any pointer at or above y = SNAP_EDGE counts.
 */
export function snapZoneAt(pointer: Point, screen: Bounds): SnapZone | null {
  const band = Math.max(64, Math.round(screen.height * 0.18));
  const cornerX = Math.max(64, Math.round(screen.width * 0.06));
  const atLeft = pointer.x <= SNAP_EDGE;
  const atRight = pointer.x >= screen.width - SNAP_EDGE;
  const atTop = pointer.y <= SNAP_EDGE;

  if (atLeft || atRight) {
    const side = atLeft ? "left" : "right";
    if (pointer.y <= band) return `top-${side}`;
    if (pointer.y >= screen.height - band) return `bottom-${side}`;
    return side;
  }
  if (atTop) {
    if (pointer.x <= cornerX) return "top-left";
    if (pointer.x >= screen.width - cornerX) return "top-right";
    return "fill";
  }
  return null;
}

/** The rectangle a snapped window occupies inside the usable area (menu bar and Dock excluded). */
export function snapRect(zone: SnapZone, area: Bounds, gap = SNAP_GAP): Rect {
  const fullW = area.width - 2 * gap;
  const fullH = area.height - 2 * gap;
  const halfW = Math.floor((area.width - 3 * gap) / 2);
  const halfH = Math.floor((area.height - 3 * gap) / 2);
  const rightX = area.width - gap - halfW;
  const bottomY = area.height - gap - halfH;
  switch (zone) {
    case "fill":
      return { x: gap, y: gap, w: fullW, h: fullH };
    case "left":
      return { x: gap, y: gap, w: halfW, h: fullH };
    case "right":
      return { x: rightX, y: gap, w: halfW, h: fullH };
    case "top-left":
      return { x: gap, y: gap, w: halfW, h: halfH };
    case "top-right":
      return { x: rightX, y: gap, w: halfW, h: halfH };
    case "bottom-left":
      return { x: gap, y: bottomY, w: halfW, h: halfH };
    case "bottom-right":
      return { x: rightX, y: bottomY, w: halfW, h: halfH };
  }
}

/**
 * Where a snapped window goes when the user drags it out of its zone: back to its previous
 * size, placed so the pointer keeps the same horizontal proportion of the title bar and the
 * same distance from the top (capped to the title height).
 */
export function unsnapRect(snapped: Rect, previous: Rect, pointer: Point): Rect {
  const ratio = snapped.w > 0 ? Math.min(1, Math.max(0, (pointer.x - snapped.x) / snapped.w)) : 0.5;
  const fromTop = Math.min(Math.max(0, pointer.y - snapped.y), TITLE_H - 8);
  return {
    x: Math.round(pointer.x - ratio * previous.w),
    y: Math.round(pointer.y - fromTop),
    w: previous.w,
    h: previous.h,
  };
}

/** Same rectangle, ignoring sub-pixel noise. */
export function sameRect(a: Rect, b: Rect): boolean {
  return Math.abs(a.x - b.x) < 1 && Math.abs(a.y - b.y) < 1 && Math.abs(a.w - b.w) < 1 && Math.abs(a.h - b.h) < 1;
}

/** Where a window without saved geometry first appears: centred, cascading per open window. */
export function defaultRect(index: number, area: Bounds, size: { w: number; h: number }): Rect {
  const w = Math.min(size.w, Math.round(area.width * 0.86));
  const h = Math.min(size.h, Math.round(area.height * 0.88));
  const offset = (index % 6) * 26;
  return clampRect({ x: (area.width - w) / 2 + offset, y: (area.height - h) / 3 + offset, w, h }, area);
}

/** Translate and scale that fit a window into its Mission Control cell. */
export type Tile = { x: number; y: number; scale: number };

/**
 * Lays windows out side by side for Mission Control: a grid with about as many columns as
 * rows, each window scaled down (never up) to fit its cell, centred. Windows keep their
 * reading order (top to bottom, then left to right) so the layout feels spatially stable.
 */
export function missionLayout(rects: readonly Rect[], area: Bounds, padding = 48, label = 28): Tile[] {
  const n = rects.length;
  if (n === 0) return [];
  const cols = Math.ceil(Math.sqrt(n * (area.width / Math.max(1, area.height)) * 0.75));
  const columns = Math.min(n, Math.max(1, cols));
  const rows = Math.ceil(n / columns);
  const cellW = (area.width - padding) / columns;
  const cellH = (area.height - padding) / rows;

  const order = rects
    .map((rect, index) => ({ rect, index }))
    .sort((a, b) => a.rect.y + a.rect.h / 2 - (b.rect.y + b.rect.h / 2) || a.rect.x - b.rect.x);

  const tiles: Tile[] = new Array<Tile>(n);
  order.forEach(({ rect, index }, slot) => {
    const row = Math.floor(slot / columns);
    const inRow = row === rows - 1 ? n - row * columns : columns;
    const col = slot % columns;
    const rowOffset = ((columns - inRow) * cellW) / 2;
    const availW = cellW - padding;
    const availH = cellH - padding - label;
    const scale = Math.min(1, availW / rect.w, availH / rect.h);
    const cx = padding / 2 + rowOffset + col * cellW + cellW / 2;
    const cy = padding / 2 + row * cellH + (cellH - label) / 2;
    tiles[index] = {
      x: Math.round(cx - (rect.w * scale) / 2),
      y: Math.round(cy - (rect.h * scale) / 2),
      scale: Math.round(scale * 1000) / 1000,
    };
  });
  return tiles;
}
