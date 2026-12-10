// Snapping while a window is dragged: which zone the pointer is in, and the rectangle that
// zone fills. Screen edges: top = maximize, sides = halves, corners = quarters. Thirds and
// two-thirds are reached from the snap bar (snapBar.ts).

import type { Bounds, Rect } from "./geometry";

export type SnapZone =
  | "maximize"
  | "left"
  | "right"
  | "top-left"
  | "top-right"
  | "bottom-left"
  | "bottom-right"
  | "left-third"
  | "center-third"
  | "right-third"
  | "left-two-thirds"
  | "right-two-thirds";

/** Each zone as a share of the workspace: [x, y, width, height], all from 0 to 1. */
export const ZONE_SHARE: Record<SnapZone, readonly [number, number, number, number]> = {
  maximize: [0, 0, 1, 1],
  left: [0, 0, 1 / 2, 1],
  right: [1 / 2, 0, 1 / 2, 1],
  "top-left": [0, 0, 1 / 2, 1 / 2],
  "top-right": [1 / 2, 0, 1 / 2, 1 / 2],
  "bottom-left": [0, 1 / 2, 1 / 2, 1 / 2],
  "bottom-right": [1 / 2, 1 / 2, 1 / 2, 1 / 2],
  "left-third": [0, 0, 1 / 3, 1],
  "center-third": [1 / 3, 0, 1 / 3, 1],
  "right-third": [2 / 3, 0, 1 / 3, 1],
  "left-two-thirds": [0, 0, 2 / 3, 1],
  "right-two-thirds": [1 / 3, 0, 2 / 3, 1],
};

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

/**
 * Rectangle a zone fills, leaving GAP around and between windows. Each share of the workspace
 * owns its gap on the right and bottom, so neighbouring zones sit exactly GAP apart.
 */
export function zoneRect(zone: SnapZone, bounds: Bounds): Rect {
  const [fx, fy, fw, fh] = ZONE_SHARE[zone];
  const spanW = bounds.width - GAP;
  const spanH = bounds.height - GAP;
  // Round the edges, not the sizes, so neighbours never drift a pixel apart.
  const x = Math.round(GAP + fx * spanW);
  const y = Math.round(GAP + fy * spanH);
  return { x, y, w: Math.round(GAP + (fx + fw) * spanW) - GAP - x, h: Math.round(GAP + (fy + fh) * spanH) - GAP - y };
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
