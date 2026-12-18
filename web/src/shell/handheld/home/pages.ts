// Splits the home screen into pages of a fixed grid, like a phone's springboard: the screen
// between the header and the Dock is `cols` x `rows` cells; an app icon takes one cell, a small
// widget 2 x 2, a wide one the full row and 2 high. Items go in order to the first free spot,
// page by page, so icons fill the space beside a small widget or under widgets that left a row
// free; a page is added once nothing fits anywhere. An item dropped by hand keeps its cell.
import type { Pin, Pins } from "./homeLayout";

/** `newPage`: this item starts a page of its own (a break placed by hand); later items stay on or after it. */
export type Sized = { id: string; w: number; h: number; newPage?: boolean };
export type Spot = { id: string; page: number; col: number; row: number; w: number; h: number };

/** Cell size the grid aims for; rows stretch to fill the height evenly. */
export const MIN_ROW = 96;
export const MIN_COL = 84;

/** Keep a two-row widget tall enough for its content, even with the smallest icons. */
export function minRowHeight(scale: number, compact = false): number {
  if (!compact) return Math.max(92, MIN_ROW * scale);
  // Give large icons and their labels the room they need.
  return Math.max(80, MIN_ROW * scale - (scale > 1 ? 4 : 12));
}

/**
 * Columns and rows that fit `width` x `height` (in CSS px, gaps included) with cells of at least
 * the minimum size, times `scale` (Settings > Appearance > Icon size). Short pages keep two
 * rows for widgets and can scroll vertically.
 */
export function gridFor(width: number, height: number, gap: number, scale = 1, compact = false): { cols: number; rows: number } {
  const fit = (space: number, min: number) => Math.floor((space + gap) / (min + gap));
  const preferredCols = fit(width, MIN_COL * scale);
  // Keep widgets in pairs on wider grids. A phone can drop below four columns when the
  // available width or larger icon sizes would otherwise leave very tight slots.
  const cols = preferredCols >= 6 ? preferredCols - (preferredCols % 2) : Math.max(2, Math.min(4, fit(width, 60 * scale)));
  return { cols, rows: Math.max(2, fit(height, minRowHeight(scale, compact))) };
}

function freeAt(used: boolean[][], col: number, row: number, w: number, h: number, rows: number): boolean {
  if (row + h > rows) return false;
  for (let r = row; r < row + h; r++) {
    for (let c = col; c < col + w; c++) if (used[r]?.[c]) return false;
  }
  return true;
}

function firstFree(used: boolean[][], w: number, h: number, cols: number, rows: number): [number, number] | null {
  for (let row = 0; row + h <= rows; row++) {
    for (let col = 0; col + w <= cols; col++) if (freeAt(used, col, row, w, h, rows)) return [col, row];
  }
  return null;
}

const blankPage = (cols: number, rows: number) => Array.from({ length: rows }, () => Array<boolean>(cols).fill(false));

function occupy(used: boolean[][], col: number, row: number, w: number, h: number): void {
  for (let r = row; r < row + h; r++) for (let c = col; c < col + w; c++) (used[r] ??= [])[c] = true;
}

/**
 * Where every item goes. Items with a pin that fits this grid and is still free go exactly
 * there, gaps around them included; the others take the first free spot in order. Pages left
 * empty are dropped. Items wider or taller than a page are clamped to it.
 */
export function paginate(items: readonly Sized[], cols: number, rows: number, pins: Pins = {}): Spot[] {
  const pages: boolean[][][] = [];
  const placed = new Map<string, Spot>();
  const size = (item: Sized) => [Math.min(item.w, cols), Math.min(item.h, rows)] as const;
  for (const item of items) {
    const pin = pins[item.id];
    const [w, h] = size(item);
    if (!pin || pin.col + w > cols) continue;
    const used = (pages[pin.page] ??= blankPage(cols, rows));
    if (!freeAt(used, pin.col, pin.row, w, h, rows)) continue;
    occupy(used, pin.col, pin.row, w, h);
    placed.set(item.id, { id: item.id, page: pin.page, col: pin.col, row: pin.row, w, h });
  }
  let first = 0;
  for (const item of items) {
    if (placed.has(item.id)) continue;
    const [w, h] = size(item);
    if (item.newPage) first = pages.length;
    for (let page = first; ; page++) {
      const used = (pages[page] ??= blankPage(cols, rows));
      const at = firstFree(used, w, h, cols, rows);
      if (!at) continue;
      occupy(used, at[0], at[1], w, h);
      placed.set(item.id, { id: item.id, page, col: at[0], row: at[1], w, h });
      break;
    }
  }
  // Pins may point past pages that are now empty: close the gaps.
  const order = [...new Set([...placed.values()].map((spot) => spot.page))].sort((a, b) => a - b);
  return items.flatMap((item) => {
    const spot = placed.get(item.id);
    return spot ? [{ ...spot, page: order.indexOf(spot.page) }] : [];
  });
}

const overlaps = (a: Spot, b: Omit<Spot, "id">) => a.page === b.page && a.col < b.col + b.w && b.col < a.col + a.w && a.row < b.row + b.h && b.row < a.row + a.h;

/**
 * Pins for every item after `id` is dropped on `target`: everything else keeps the cell it shows
 * in now. Items it lands on move to the cell it left when they fit there, or else to the first
 * free spot.
 */
export function dropAt(spots: readonly Spot[], id: string, target: Pin): Pins {
  const moved = spots.find((spot) => spot.id === id);
  const pins: Pins = {};
  for (const spot of spots) pins[spot.id] = { page: spot.page, col: spot.col, row: spot.row };
  if (!moved) return pins;
  pins[id] = target;
  const landed = { ...moved, ...target };
  const hit = spots.filter((spot) => spot.id !== id && overlaps(spot, landed));
  let swapped = false;
  for (const spot of hit) {
    const fitsOld: boolean = !swapped && spot.w <= moved.w && spot.h <= moved.h;
    if (fitsOld) pins[spot.id] = { page: moved.page, col: moved.col, row: moved.row };
    else delete pins[spot.id];
    swapped ||= fitsOld;
  }
  return pins;
}

/** Number of pages the spots use (at least one). */
export function pageCount(spots: readonly Spot[]): number {
  return Math.max(1, ...spots.map((s) => s.page + 1));
}
