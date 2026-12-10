// Geometry of dragging one item of a list or grid to another place: which slot the finger is
// over, and where every other item steps aside to while it does.

export type Box = { left: number; top: number; right: number; bottom: number };

/** The slot under (x, y), or the one whose centre is nearest when the point is between slots. */
export function slotAt(slots: readonly Box[], x: number, y: number): number {
  const inside = slots.findIndex((s) => x >= s.left && x <= s.right && y >= s.top && y <= s.bottom);
  if (inside !== -1) return inside;
  let best = 0;
  let bestDistance = Number.POSITIVE_INFINITY;
  slots.forEach((s, index) => {
    const distance = Math.hypot((s.left + s.right) / 2 - x, (s.top + s.bottom) / 2 - y);
    if (distance < bestDistance) [best, bestDistance] = [index, distance];
  });
  return best;
}

/** The slot item `index` shows in while the item at `from` is held over slot `to`. */
export function slotWhileMoving(index: number, from: number, to: number): number {
  if (index === from) return to;
  if (from < to && index > from && index <= to) return index - 1;
  if (to < from && index >= to && index < from) return index + 1;
  return index;
}
