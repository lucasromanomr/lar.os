import { describe, expect, it } from "vitest";
import { GAP, zoneRect } from "./snap";
import { BAR_TRIGGER, LAYOUTS, TOUCH_SCALE, barCellAt, barGeometry, barVisible } from "./snapBar";

const bounds = { width: 1200, height: 800 };
function at<T>(list: readonly T[], i: number): T {
  const item = list[i];
  if (item === undefined) throw new Error(`no item ${i}`);
  return item;
}
const centre = (r: { x: number; y: number; w: number; h: number }) => [r.x + r.w / 2, r.y + r.h / 2] as const;

describe("barGeometry", () => {
  it("centres the bar at the top with one picture per layout", () => {
    const g = barGeometry(bounds);
    expect(g.pictures).toHaveLength(LAYOUTS.length);
    expect(g.bar.x * 2 + g.bar.w).toBe(bounds.width);
    expect(g.cells).toHaveLength(LAYOUTS.flat().length);
  });

  it("grows for touch", () => {
    expect(barGeometry(bounds, TOUCH_SCALE).bar.w).toBeGreaterThan(barGeometry(bounds).bar.w);
  });
});

describe("barCellAt", () => {
  const g = barGeometry(bounds);

  it("finds every part from its centre", () => {
    for (const cell of g.cells) {
      const [x, y] = centre(cell.rect);
      expect(barCellAt(x, y, g)).toEqual(cell);
    }
  });

  it("gives the nearest part of the picture for a point in a gap", () => {
    const halves = at(g.pictures, 0);
    const leftEdge = barCellAt(halves.x + halves.w / 2 - 0.5, halves.y + 2, g);
    expect(leftEdge?.zone).toBe("left");
  });

  it("is empty between pictures and outside the bar", () => {
    const first = at(g.pictures, 0);
    const second = at(g.pictures, 1);
    expect(barCellAt((first.x + first.w + second.x) / 2, first.y + 5, g)).toBeNull();
    expect(barCellAt(5, 5, g)).toBeNull();
  });
});

describe("barVisible", () => {
  const g = barGeometry(bounds);

  it("shows near the top and stays while the pointer is just below the bar", () => {
    expect(barVisible(BAR_TRIGGER, false, g)).toBe(true);
    expect(barVisible(g.bar.y + g.bar.h + 10, false, g)).toBe(false);
    expect(barVisible(g.bar.y + g.bar.h + 10, true, g)).toBe(true);
    expect(barVisible(400, true, g)).toBe(false);
  });
});

describe("thirds", () => {
  it("tile the width with a gap between them", () => {
    const [a, b, c] = [zoneRect("left-third", bounds), zoneRect("center-third", bounds), zoneRect("right-third", bounds)];
    expect(b.x - (a.x + a.w)).toBe(GAP);
    expect(c.x - (b.x + b.w)).toBe(GAP);
    expect(c.x + c.w).toBe(bounds.width - GAP);
    const two = zoneRect("left-two-thirds", bounds);
    expect(c.x - (two.x + two.w)).toBe(GAP);
  });
});
