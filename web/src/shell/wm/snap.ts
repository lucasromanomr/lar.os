// Snapping while a window is dragged: which zone the pointer is in, and the rectangle that
// zone fills. Zones follow the screen edges: top = maximize, sides = halves, corners = quarters.

import type { Bounds, Rect } from "./geometry";

export type SnapZone = "maximize" | "left" | "right" | "top-left" | "top-right" | "bottom-left" | "bottom-right";

/** Pointer distance from a screen edge that arms a snap. */
export const EDGE = 6;
/** Height of the corner areas along the left and right edges. */
export const CORNER = 96;
/** Space between snapped windows and the workspace edges. */
export const GAP = 8;

/**
 * Zone under the pointer, in workspace coordinates. The top edge only counts away from the
 * corners, and the sides check the corners first.
 */
export function zoneAt(x: number, y: number, bounds: Bounds): SnapZone | null {
  const left = x <= EDGE;
  const right = x >= bounds.width - EDGE;
  if (left || right) {
    const side = left ? "left" : "right";
    if (y <= CORNER) return `top-${side}`;
    if (y >= bounds.height - CORNER) return `bottom-${side}`;
    return side;
  }
  if (y <= EDGE) return "maximize";
  return null;
}

/** Rectangle a zone fills, leaving GAP around and between windows. */
export function zoneRect(zone: SnapZone, bounds: Bounds): Rect {
  const fullW = bounds.width - GAP * 2;
  const fullH = bounds.height - GAP * 2;
  const halfW = (fullW - GAP) / 2;
  const halfH = (fullH - GAP) / 2;
  const rightX = GAP + halfW + GAP;
  const bottomY = GAP + halfH + GAP;
  const rects: Record<SnapZone, Rect> = {
    maximize: { x: GAP, y: GAP, w: fullW, h: fullH },
    left: { x: GAP, y: GAP, w: halfW, h: fullH },
    right: { x: rightX, y: GAP, w: halfW, h: fullH },
    "top-left": { x: GAP, y: GAP, w: halfW, h: halfH },
    "top-right": { x: rightX, y: GAP, w: halfW, h: halfH },
    "bottom-left": { x: GAP, y: bottomY, w: halfW, h: halfH },
    "bottom-right": { x: rightX, y: bottomY, w: halfW, h: halfH },
  };
  const r = rects[zone];
  return { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.w), h: Math.round(r.h) };
}

/**
 * Where a snapped window goes when the user starts dragging it away: back to its old size,
 * placed so the pointer keeps the same relative spot on the title bar.
 */
export function unsnapRect(snapped: Rect, restore: Rect, pointerX: number): Rect {
  const ratio = snapped.w > 0 ? (pointerX - snapped.x) / snapped.w : 0.5;
  return {
    x: Math.round(pointerX - ratio * restore.w),
    y: snapped.y,
    w: restore.w,
    h: restore.h,
  };
}

/** Keyboard snapping: the zone an arrow key moves a window to from where it is now. */
export function zoneForArrow(current: SnapZone | null, arrow: "left" | "right" | "up" | "down"): SnapZone | null {
  if (arrow === "up") return current === "left" ? "top-left" : current === "right" ? "top-right" : "maximize";
  if (arrow === "down") {
    if (current === "left") return "bottom-left";
    if (current === "right") return "bottom-right";
    return null;
  }
  return arrow;
}
