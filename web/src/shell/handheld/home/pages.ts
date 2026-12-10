// Splits the home screen into pages of a fixed grid, like a phone's springboard: the screen
// between the header and the Dock is `cols` x `rows` cells; an app icon takes one cell, a small
// widget 2 x 2, a wide one the full row and 2 high. Items go in order to the first free spot,
// page by page, so icons fill the space beside a small widget or under widgets that left a row
// free; a page is added once nothing fits anywhere.

/** `newPage`: this item starts a page of its own (a break placed by hand); later items stay on or after it. */
export type Sized = { id: string; w: number; h: number; newPage?: boolean };
export type Spot = { id: string; page: number; col: number; row: number; w: number; h: number };

/** Cell size the grid aims for; rows stretch to fill the height evenly. */
export const MIN_ROW = 96;
export const MIN_COL = 84;

/** Columns and rows that fit `width` x `height` (in CSS px, gaps included) with cells of at least the minimum size. */
export function gridFor(width: number, height: number, gap: number): { cols: number; rows: number } {
  const fit = (space: number, min: number) => Math.max(1, Math.floor((space + gap) / (min + gap)));
  // Even column counts keep 2-wide widgets in pairs.
  const cols = Math.max(4, fit(width, MIN_COL) - (fit(width, MIN_COL) % 2));
  return { cols, rows: Math.max(2, fit(height, MIN_ROW)) };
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

/** Where every item goes; items wider or taller than a page are clamped to it. */
export function paginate(items: readonly Sized[], cols: number, rows: number): Spot[] {
  const pages: boolean[][][] = [];
  const spots: Spot[] = [];
  let first = 0;
  for (const item of items) {
    const w = Math.min(item.w, cols);
    const h = Math.min(item.h, rows);
    if (item.newPage) first = pages.length;
    for (let page = first; ; page++) {
      pages[page] ??= Array.from({ length: rows }, () => Array<boolean>(cols).fill(false));
      const used = pages[page] ?? [];
      const at = firstFree(used, w, h, cols, rows);
      if (at) {
        const [col, row] = at;
        for (let r = row; r < row + h; r++) for (let c = col; c < col + w; c++) (used[r] ??= [])[c] = true;
        spots.push({ id: item.id, page, col, row, w, h });
        break;
      }
    }
  }
  return spots;
}

/** Number of pages the spots use (at least one). */
export function pageCount(spots: readonly Spot[]): number {
  return Math.max(1, ...spots.map((s) => s.page + 1));
}
