import { describe, expect, it } from "vitest";
import { CELL, ORIGIN, cellToPoint, cellToScreen, coveredCells, dropIcon, firstCells, gridFor, placeIcons, pointToCell, screenToPoint } from "./grid";

const grid = { cols: 4, rows: 3 };

describe("gridFor", () => {
  it("counts only whole cells above the Dock", () => {
    expect(gridFor(ORIGIN.x + 4 * CELL.w + 5, ORIGIN.y + 3 * CELL.h)).toEqual({ cols: 4, rows: 3 });
    expect(gridFor(10, 10)).toEqual({ cols: 0, rows: 0 });
  });
});

describe("pointToCell", () => {
  it("rounds to the nearest cell and stays inside the grid", () => {
    expect(pointToCell(cellToPoint({ col: 2, row: 1 }), grid)).toEqual({ col: 2, row: 1 });
    expect(pointToCell({ x: ORIGIN.x + CELL.w * 0.6, y: ORIGIN.y }, grid)).toEqual({ col: 1, row: 0 });
    expect(pointToCell({ x: 99_999, y: -50 }, grid)).toEqual({ col: 3, row: 0 });
  });
});

describe("placeIcons", () => {
  it("fills free cells column by column after the reserved ones", () => {
    const placed = placeIcons(["a", "b", "c"], new Map(), firstCells(2, grid), grid);
    expect([...placed.values()]).toEqual([{ col: 0, row: 2 }, { col: 1, row: 0 }, { col: 1, row: 1 }]);
  });

  it("keeps saved spots and moves a clash to the nearest free cell", () => {
    const spot = cellToPoint({ col: 3, row: 2 });
    const saved = new Map([["a", spot], ["b", spot]]);
    const placed = placeIcons(["a", "b"], saved, [], grid);
    expect(placed.get("a")).toEqual({ col: 3, row: 2 });
    expect(placed.get("b")).toEqual({ col: 2, row: 2 }); // tie with (3,1): earlier column wins
  });

  it("does not put a saved icon on a link", () => {
    const placed = placeIcons(["a"], new Map([["a", cellToPoint({ col: 0, row: 0 })]]), firstCells(1, grid), grid);
    expect(placed.get("a")).toEqual({ col: 0, row: 1 });
  });

  it("leaves out icons that do not fit", () => {
    expect(placeIcons(["a", "b"], new Map(), [], { cols: 1, rows: 1 }).size).toBe(1);
  });

  it("reserves every scaled cell that even partly touches a widget", () => {
    const scale = 1.25;
    const widget = { x: 225, y: 180, w: 100, h: 15 };
    const reserved = coveredCells(grid, scale, [widget]);
    expect(reserved).toEqual([{ col: 1, row: 0 }, { col: 2, row: 0 }]);
    const saved = new Map([["app", cellToPoint({ col: 1, row: 0 })]]);
    expect(placeIcons(["app"], saved, reserved, grid).get("app")).toEqual({ col: 0, row: 0 });
  });
});

describe("dropIcon", () => {
  it("moves only the dropped icon and never onto another", () => {
    const placed = new Map([["a", { col: 0, row: 0 }], ["b", { col: 2, row: 0 }]]);
    const moved = dropIcon("a", cellToPoint({ col: 2, row: 0 }), placed, [], grid);
    expect(moved.get("b")).toEqual({ col: 2, row: 0 });
    expect(moved.get("a")).not.toEqual({ col: 2, row: 0 });
    expect(dropIcon("a", cellToPoint({ col: 3, row: 2 }), placed, [], grid).get("a")).toEqual({ col: 3, row: 2 });
  });
});

describe("icon size", () => {
  it("fits fewer cells for bigger icons", () => {
    const width = ORIGIN.x + 10 * CELL.w;
    const height = ORIGIN.y + 5 * CELL.h;
    expect(gridFor(width, height)).toEqual({ cols: 10, rows: 5 });
    expect(gridFor(width, height, 1.25)).toEqual({ cols: 8, rows: 4 });
  });

  it("keeps stored positions in unscaled pixels", () => {
    const cell = { col: 3, row: 2 };
    const onScreen = cellToScreen(cell, 1.3);
    expect(onScreen).toEqual({ x: ORIGIN.x + 3 * CELL.w * 1.3, y: ORIGIN.y + 2 * CELL.h * 1.3 });
    const back = screenToPoint(onScreen, 1.3);
    expect(back.x).toBeCloseTo(cellToPoint(cell).x);
    expect(back.y).toBeCloseTo(cellToPoint(cell).y);
    expect(cellToScreen(cell, 1)).toEqual(cellToPoint(cell));
  });
});
