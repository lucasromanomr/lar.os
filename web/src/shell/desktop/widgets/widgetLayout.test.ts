import { describe, expect, it } from "vitest";
import { DEFAULT_WIDGETS } from "./widgetStore";
import { STEP, defaultSpot, dropSpot, gridSpots, placedOf, widgetSpots } from "./widgetLayout";

const WIDGETS = DEFAULT_WIDGETS.map(placedOf);

const boxesOf = (spots: ReturnType<typeof widgetSpots>) => spots.map(({ spot, size }) => ({ ...spot, ...size }));
const touching = (a: { x: number; y: number; w: number; h: number }, b: typeof a) =>
  a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

describe("widget layout", () => {
  it("defaults to a column at the top right that does not overlap", () => {
    const boxes = boxesOf(widgetSpots(WIDGETS, new Map(), 1440, 900));
    expect(boxes).toHaveLength(WIDGETS.length);
    expect(Math.max(...boxes.map((b) => b.x + b.w))).toBe(1440 - 24);
    const pairs = boxes.flatMap((a, i) => boxes.slice(i + 1).map((b) => touching(a, b)));
    expect(pairs.every((hit) => !hit)).toBe(true);
  });

  it("puts the defaults on the grid", () => {
    const spots = widgetSpots(WIDGETS, new Map(), 1440, 900);
    for (const { id, spot } of spots) expect(spot).toEqual(defaultSpot(id, 1440));
  });

  it("snaps a saved spot to the nearest grid cell inside the screen", () => {
    const spots = widgetSpots(WIDGETS, new Map([["widget:uptime", { x: 101, y: 203 }]]), 1440, 900);
    const spot = spots.find((w) => w.id === "widget:uptime")?.spot;
    const grid = gridSpots({ w: 168, h: 168 }, 1440, 900);
    expect(grid).toContainEqual(spot);
    expect(Math.abs((spot?.x ?? 0) - 101)).toBeLessThanOrEqual(STEP / 2);
  });

  it("never drops a widget onto another; it takes the nearest free cell", () => {
    const spots = widgetSpots(WIDGETS, new Map(), 1440, 900);
    const storage = spots.find((s) => s.id === "widget:storage");
    const target = dropSpot("widget:uptime", storage?.spot ?? { x: 0, y: 0 }, spots, 1440, 900);
    const others = boxesOf(spots.filter((s) => s.id !== "widget:uptime"));
    if (!target) throw new Error("Expected a drop target for the uptime widget");
    for (const other of others) expect(touching({ ...target, w: 168, h: 168 }, other)).toBe(false);
  });

  it("adds a new widget next to the top of the column, on the nearest free cell", () => {
    const spots = widgetSpots([...WIDGETS, { id: "widget:system-2", size: { w: 168, h: 168 } }], new Map(), 1440, 900);
    const added = spots.at(-1);
    const others = boxesOf(spots.slice(0, -1));
    for (const other of others) expect(touching({ ...(added?.spot ?? { x: 0, y: 0 }), w: 168, h: 168 }, other)).toBe(false);
    expect(added?.spot).toEqual({ x: 880, y: 76 });
  });

  it("fits only the widgets with room and avoids the first icon cell", () => {
    const addTile = { x: 16, y: 76, w: 96, h: 104 };
    const narrow = widgetSpots(WIDGETS, new Map(), 470, 270, [addTile]);
    expect(narrow.map(({ id }) => id)).toEqual(["widget:storage"]);
    for (const box of boxesOf(narrow)) {
      expect(touching(box, addTile)).toBe(false);
      expect(box.x + box.w).toBeLessThan(470);
      expect(box.y + box.h).toBeLessThan(270);
    }
    expect(widgetSpots(WIDGETS, new Map(), 1440, 900)).toHaveLength(4);
  });

  it("keeps the current spot when no other cell clears the icon", () => {
    const row = widgetSpots(WIDGETS.slice(0, 1), new Map(), 420, 270);
    const icon = { x: 230, y: 76, w: 96, h: 104 };
    const shifted = dropSpot("widget:storage", icon, row, 420, 270, [icon]);
    expect(shifted).toEqual(row[0]?.spot);
  });
});
