// Desktop icon grid: icons sit in cells like on a Mac desktop. New icons fill the first free
// cell, column by column; a dropped icon goes to the nearest free cell. Positions are stored
// in pixels so a different screen size keeps them, and are fitted back into the grid on load.
// Settings > Appearance > Icon size scales the cells on screen (`scale`); stored positions stay
// in unscaled pixels, so every device keeps the same arrangement whatever its icon size.

/** Cell size and where the grid starts, in CSS px; matches the link column. */
export const CELL = { w: 96, h: 104 };
export const ORIGIN = { x: 16, y: 76 };
export const ADD_LINK_CELL = { col: 0, row: 0 };

export type Point = { x: number; y: number };
export type Cell = { col: number; row: number };
export type Grid = { cols: number; rows: number };

/** Counts whole scaled cells in the measured desktop area, which already excludes the Dock. */
export function gridFor(width: number, height: number, scale = 1): Grid {
  return {
    cols: Math.max(0, Math.floor((width - ORIGIN.x) / (CELL.w * scale))),
    rows: Math.max(0, Math.floor((height - ORIGIN.y) / (CELL.h * scale))),
  };
}

/** Where a cell starts, in the unscaled pixels positions are stored in. */
export const cellToPoint = ({ col, row }: Cell): Point => ({ x: ORIGIN.x + col * CELL.w, y: ORIGIN.y + row * CELL.h });

/** Where a cell starts on screen, with cells `scale` times the base size. */
export const cellToScreen = ({ col, row }: Cell, scale: number): Point => ({ x: ORIGIN.x + col * CELL.w * scale, y: ORIGIN.y + row * CELL.h * scale });

/** The whole cell, including its gutter, in the same coordinates as desktop widgets. */
export const cellBounds = (cell: Cell, scale: number) => ({ ...cellToScreen(cell, scale), w: CELL.w * scale, h: CELL.h * scale });

/** Cells touched by a widget are unavailable to icons at any icon size. */
export function coveredCells(grid: Grid, scale: number, boxes: readonly (Point & { w: number; h: number })[]): Cell[] {
  return firstCells(grid.cols * grid.rows, grid).filter((cell) => {
    const { x, y, w, h } = cellBounds(cell, scale);
    return boxes.some((box) => x < box.x + box.w && box.x < x + w && y < box.y + box.h && box.y < y + h);
  });
}

/** A point on screen (cells `scale` times the base size) in the unscaled pixels of `pointToCell`. */
export const screenToPoint = ({ x, y }: Point, scale: number): Point => ({ x: ORIGIN.x + (x - ORIGIN.x) / scale, y: ORIGIN.y + (y - ORIGIN.y) / scale });

/** The cell a point falls nearest to, kept inside the grid. */
export function pointToCell({ x, y }: Point, grid: Grid): Cell {
  const clamp = (v: number, max: number) => Math.min(Math.max(v, 0), max - 1);
  return { col: clamp(Math.round((x - ORIGIN.x) / CELL.w), grid.cols), row: clamp(Math.round((y - ORIGIN.y) / CELL.h), grid.rows) };
}

const key = ({ col, row }: Cell) => `${col}:${row}`;

/** The free cell closest to `wanted` (ties: earlier column, then earlier row), or null when the grid is full. */
export function nearestFree(wanted: Cell, taken: ReadonlySet<string>, grid: Grid): Cell | null {
  let best: Cell | null = null;
  let bestDistance = Infinity;
  for (let col = 0; col < grid.cols; col++) {
    for (let row = 0; row < grid.rows; row++) {
      if (taken.has(key({ col, row }))) continue;
      const distance = Math.hypot(col - wanted.col, row - wanted.row);
      if (distance < bestDistance) {
        best = { col, row };
        bestDistance = distance;
      }
    }
  }
  return best;
}

/** The first `count` cells in column order: what the link shortcuts take. */
export function firstCells(count: number, grid: Grid): Cell[] {
  return Array.from({ length: count }, (_, i) => ({ col: Math.floor(i / grid.rows), row: i % grid.rows }));
}

/**
 * Places every icon: saved ones at their saved spot (fitted into the grid, moved aside if the
 * cell is taken), new ones in the first free cell. Icons beyond a full grid are left out.
 */
export function placeIcons(ids: readonly string[], saved: ReadonlyMap<string, Point>, reserved: readonly Cell[], grid: Grid): Map<string, Cell> {
  const taken = new Set(reserved.map(key));
  const placed = new Map<string, Cell>();
  const put = (id: string, wanted: Cell) => {
    const cell = nearestFree(wanted, taken, grid);
    if (!cell) return;
    taken.add(key(cell));
    placed.set(id, cell);
  };
  for (const id of ids) {
    const point = saved.get(id);
    if (point) put(id, pointToCell(point, grid));
  }
  for (const id of ids) {
    if (placed.has(id) || saved.has(id)) continue;
    const free = firstCells(grid.cols * grid.rows, grid).find((cell) => !taken.has(key(cell)));
    if (free) put(id, free);
  }
  return placed;
}

/** Moves one icon to the free cell nearest the drop point; the others stay. */
export function dropIcon(id: string, drop: Point, placed: ReadonlyMap<string, Cell>, reserved: readonly Cell[], grid: Grid): Map<string, Cell> {
  const taken = new Set([...reserved.map(key), ...[...placed].filter(([other]) => other !== id).map(([, cell]) => key(cell))]);
  const cell = nearestFree(pointToCell(drop, grid), taken, grid);
  const next = new Map(placed);
  if (cell) next.set(id, cell);
  return next;
}
