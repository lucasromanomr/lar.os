import { describe, expect, it } from "vitest";
import { KEEP_VISIBLE, MIN_SIZE, TITLE_H, clampRect, defaultRect, NO_RESERVE, desktopReserve, resizeRect } from "./geometry";

const bounds = { width: 1200, height: 800 };

describe("clampRect", () => {
  it("keeps part of the window and its title bar on screen", () => {
    const r = clampRect({ x: 5000, y: 5000, w: 500, h: 400 }, bounds);
    expect(r.x).toBe(1200 - KEEP_VISIBLE);
    expect(r.y).toBe(800 - TITLE_H);
    const l = clampRect({ x: -5000, y: -40, w: 500, h: 400 }, bounds);
    expect(l.x).toBe(KEEP_VISIBLE - 500);
    expect(l.y).toBe(0);
  });

  it("enforces the minimum and the workspace size", () => {
    expect(clampRect({ x: 0, y: 0, w: 10, h: 10 }, bounds)).toMatchObject(MIN_SIZE);
    expect(clampRect({ x: 0, y: 0, w: 5000, h: 5000 }, bounds)).toMatchObject({ w: 1200, h: 800 });
  });
});

describe("defaultRect", () => {
  it("centres the preferred size and cascades", () => {
    const first = defaultRect(0, bounds, { w: 800, h: 600 });
    const second = defaultRect(1, bounds, { w: 800, h: 600 });
    expect(first.x).toBe(200);
    expect(second.x - first.x).toBe(28);
  });

  it("keeps clear of the links and widgets when the window fits between them", () => {
    const wide = { width: 1440, height: 816 };
    const reserve = desktopReserve(wide);
    expect(reserve).toEqual({ left: 104, right: 388 });
    expect(defaultRect(0, wide, { w: 800, h: 600 }, reserve)).toMatchObject({ x: 178, w: 800 });
    // A little too wide: narrowed to the room between the columns.
    expect(defaultRect(0, wide, { w: 1100, h: 600 }, reserve)).toMatchObject({ x: 128, w: 900 });
    // Far too wide: centred on the whole workspace, over the columns.
    expect(defaultRect(0, { width: 1200, height: 816 }, { w: 1100, h: 600 }, reserve)).toMatchObject({ x: 60, w: 1080 });
    expect(desktopReserve({ width: 1180, height: 816 })).toEqual(NO_RESERVE);
    expect(desktopReserve({ width: 1440, height: 556 })).toEqual(NO_RESERVE);
  });
});

describe("resizeRect", () => {
  const start = { x: 100, y: 100, w: 600, h: 400 };

  it("moves only the dragged edges", () => {
    expect(resizeRect(start, "se", 50, 20)).toEqual({ x: 100, y: 100, w: 650, h: 420 });
    expect(resizeRect(start, "nw", 50, 20)).toEqual({ x: 150, y: 120, w: 550, h: 380 });
  });

  it("stops at the minimum without moving the far edge", () => {
    const r = resizeRect(start, "w", 1000, 0);
    expect(r.w).toBe(MIN_SIZE.w);
    expect(r.x + r.w).toBe(700);
  });
});
