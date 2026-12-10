// Mission Control layout: every open window shrunk into a grid so all of them are visible
// at once. Pure geometry; the desktop animates each window from its rect to its tile.

import type { Bounds, Rect } from "./geometry";

/** Where one window is drawn in the overview, and how much it is shrunk. */
export type Tile = { id: string; rect: Rect; scale: number };

export type OverviewOptions = {
  /** Space kept free around the whole grid. */
  padding?: number;
  /** Space between cells. */
  gap?: number;
  /** Height reserved under each tile for the app name. */
  label?: number;
};

type Item = { id: string; rect: Rect };

/** Shrinks (never enlarges) a window to fit a cell, keeping its aspect ratio. */
function fit(item: Item, cellW: number, cellH: number): number {
  return Math.max(0, Math.min(1, cellW / item.rect.w, cellH / item.rect.h));
}

/** Total area the windows keep in cells of this size; the grid with the most area wins. */
function score(items: Item[], cellW: number, cellH: number): number {
  return items.reduce((sum, item) => sum + fit(item, cellW, cellH) ** 2 * item.rect.w * item.rect.h, 0);
}

/**
 * Lays the windows out in rows, in the order given (opening order, so tiles do not jump around).
 * Tries every column count and keeps the one where the windows stay biggest; rows are centred,
 * so a short last row sits in the middle.
 */
export function overviewLayout(items: Item[], bounds: Bounds, options: OverviewOptions = {}): Tile[] {
  const { padding = 48, gap = 32, label = 28 } = options;
  const n = items.length;
  if (n === 0) return [];
  const areaW = Math.max(0, bounds.width - 2 * padding);
  const areaH = Math.max(0, bounds.height - 2 * padding);

  let best = { cols: 1, cellW: 0, cellH: 0, score: -1 };
  for (let cols = 1; cols <= n; cols += 1) {
    const rows = Math.ceil(n / cols);
    const cellW = (areaW - (cols - 1) * gap) / cols;
    const cellH = (areaH - (rows - 1) * gap) / rows - label;
    if (cellW <= 0 || cellH <= 0) continue;
    const s = score(items, cellW, cellH);
    if (s > best.score) best = { cols, cellW, cellH, score: s };
  }

  const { cols, cellW, cellH } = best;
  const rows = Math.ceil(n / cols);
  const gridH = rows * (cellH + label) + (rows - 1) * gap;
  const top = padding + (areaH - gridH) / 2;
  return items.map((item, index) => {
    const row = Math.floor(index / cols);
    const inRow = Math.min(cols, n - row * cols);
    const col = index - row * cols;
    const rowW = inRow * cellW + (inRow - 1) * gap;
    const left = padding + (areaW - rowW) / 2;
    const scale = fit(item, cellW, cellH);
    const w = item.rect.w * scale;
    const h = item.rect.h * scale;
    const x = left + col * (cellW + gap) + (cellW - w) / 2;
    const y = top + row * (cellH + label + gap) + (cellH - h) / 2;
    return { id: item.id, rect: { x, y, w, h }, scale };
  });
}
