import { describe, expect, it } from "vitest";
import { STEP, WIDGETS, defaultSpot, dropSpot, gridSpots, widgetSpots } from "./widgetLayout";

const boxesOf = (spots: ReturnType<typeof widgetSpots>) => spots.map(({ spot, size }) => ({ ...spot, ...size }));
const touching = (a: { x: number; y: number; w: number; h: number }, b: typeof a) =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

describe("widget layout", () => {
  it("defaults to a column at the top right that does not overlap", () => {
    const boxes = boxesOf(widgetSpots(new Map(), 1440, 900));
    expect(boxes).toHaveLength(WIDGETS.length);
    expect(Math.max(...boxes.map((b) => b.x + b.w))).toBe(1440 - 24);
    const pairs = boxes.flatMap((a, i) => boxes.slice(i + 1).map((b) => touching(a, b)));
    expect(pairs.every((hit) => !hit)).toBe(true);
  });

  it("puts the defaults on the grid", () => {
    const spots = widgetSpots(new Map(), 1440, 900);
    for (const { id, spot } of spots) expect(spot).toEqual(defaultSpot(id, 1440));
  });

  it("snaps a saved spot to the nearest grid cell inside the screen", () => {
    const spots = widgetSpots(new Map([["widget:uptime", { x: 101, y: 203 }]]), 1440, 900);
    const spot = spots.find((w) => w.id === "widget:uptime")?.spot;
    const grid = gridSpots({ w: 168, h: 168 }, 1440, 900);
    expect(grid).toContainEqual(spot);
    expect(Math.abs((spot?.x ?? 0) - 101)).toBeLessThanOrEqual(STEP / 2);
  });

  it("never drops a widget onto another; it takes the nearest free cell", () => {
    const spots = widgetSpots(new Map(), 1440, 900);
    const storage = spots.find((s) => s.id === "widget:storage");
    const target = dropSpot("widget:uptime", storage?.spot ?? { x: 0, y: 0 }, spots, 1440, 900);
    const others = boxesOf(spots.filter((s) => s.id !== "widget:uptime"));
    for (const other of others) expect(touching({ ...target, w: 168, h: 168 }, other)).toBe(false);
  });
});
