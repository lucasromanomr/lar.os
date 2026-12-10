// The snap bar: while a window is dragged near the top of the screen, a strip of small layout
// pictures appears there. Each picture is split into the zones of one layout; dropping the
// window on a part snaps it into that zone. Geometry lives here so it can be tested and so
// the drag code and the drawing share one source.

import type { Bounds, Rect } from "./geometry";
import { type SnapZone, ZONE_SHARE } from "./snap";

/** The layouts offered, left to right. Each lists the zones its picture is split into. */
export const LAYOUTS: readonly (readonly SnapZone[])[] = [
  ["left", "right"],
  ["left-third", "center-third", "right-third"],
  ["left-two-thirds", "right-third"],
  ["left-third", "right-two-thirds"],
  ["top-left", "top-right", "bottom-left", "bottom-right"],
  ["maximize"],
];

/** Size of one layout picture and spacing, in CSS px, before the touch scale. */
const PICTURE = { w: 64, h: 40 };
const SPACING = 10;
const PADDING = 10;
const TOP = 12;
/** Gap between the parts of one picture. */
const INNER_GAP = 2;
/** Pointer this close to the top of the workspace shows the bar. */
export const BAR_TRIGGER = 24;
/** Once shown, the bar stays while the pointer is above its bottom plus this much. */
const BAR_KEEP = 48;
/** Bigger pictures for fingers. */
export const TOUCH_SCALE = 1.4;

export type BarCell = { zone: SnapZone; layout: number; rect: Rect };
export type BarGeometry = { bar: Rect; pictures: Rect[]; cells: BarCell[] };

/** Where the bar, its pictures and their parts sit, centred at the top of the workspace. */
export function barGeometry(bounds: Bounds, scale = 1): BarGeometry {
  const pw = Math.round(PICTURE.w * scale);
  const ph = Math.round(PICTURE.h * scale);
  const spacing = Math.round(SPACING * scale);
  const padding = Math.round(PADDING * scale);
  const width = LAYOUTS.length * pw + (LAYOUTS.length - 1) * spacing + 2 * padding;
  const bar: Rect = { x: Math.round((bounds.width - width) / 2), y: TOP, w: width, h: ph + 2 * padding };
  const pictures: Rect[] = [];
  const cells: BarCell[] = [];
  LAYOUTS.forEach((zones, layout) => {
    const picture: Rect = { x: bar.x + padding + layout * (pw + spacing), y: bar.y + padding, w: pw, h: ph };
    pictures.push(picture);
    for (const zone of zones) {
      const [fx, fy, fw, fh] = ZONE_SHARE[zone];
      cells.push({
        zone,
        layout,
        rect: {
          x: picture.x + fx * pw + INNER_GAP / 2,
          y: picture.y + fy * ph + INNER_GAP / 2,
          w: fw * pw - INNER_GAP,
          h: fh * ph - INNER_GAP,
        },
      });
    }
  });
  return { bar, pictures, cells };
}

/** Whether the bar should show for a pointer at workspace height `y`. */
export function barVisible(y: number, shown: boolean, geometry: BarGeometry): boolean {
  if (y <= BAR_TRIGGER) return true;
  return shown && y <= geometry.bar.y + geometry.bar.h + BAR_KEEP;
}

/** The part under the pointer; the gaps between parts count for the nearest part of that picture. */
export function barCellAt(x: number, y: number, geometry: BarGeometry): BarCell | null {
  const layout = geometry.pictures.findIndex(
    (p) => x >= p.x && x <= p.x + p.w && y >= p.y && y <= p.y + p.h,
  );
  if (layout < 0) return null;
  let best: BarCell | null = null;
  let bestDistance = Infinity;
  for (const cell of geometry.cells) {
    if (cell.layout !== layout) continue;
    const dx = Math.max(cell.rect.x - x, 0, x - (cell.rect.x + cell.rect.w));
    const dy = Math.max(cell.rect.y - y, 0, y - (cell.rect.y + cell.rect.h));
    const distance = Math.hypot(dx, dy);
    if (distance < bestDistance) {
      best = cell;
      bestDistance = distance;
    }
  }
  return best;
}

/** What the desktop draws while a window is dragged: the target zone and the bar state. */
export type DragPreview = { zone: SnapZone | null; bar: boolean; cell: BarCell | null };
