import { describe, expect, it } from "vitest";
import { dropAt, gridFor, pageCount, paginate } from "./pages";

const icon = (id: string) => ({ id, w: 1, h: 1 });

describe("gridFor", () => {
  it("fits an iPhone and an iPad in portrait", () => {
    expect(gridFor(350, 560, 12)).toEqual({ cols: 4, rows: 5 });
    expect(gridFor(724, 900, 12)).toEqual({ cols: 6, rows: 8 });
  });

  it("fits another row onto a compact phone page", () => {
    expect(gridFor(350, 560, 8, 1, true)).toEqual({ cols: 4, rows: 6 });
  });

  it("fits fewer, bigger cells for bigger icons", () => {
    expect(gridFor(350, 560, 12, 1.3)).toEqual({ cols: 4, rows: 4 });
    expect(gridFor(724, 900, 12, 1.3)).toEqual({ cols: 6, rows: 6 });
    expect(gridFor(724, 900, 12, 0.76)).toEqual({ cols: 8, rows: 8 });
  });

  it("uses the inset width for a narrow screen with large icons", () => {
    expect(gridFor(275, 320, 12, 1.3)).toEqual({ cols: 3, rows: 2 });
  });

  it("keeps two rows for widgets when the page needs to scroll", () => {
    expect(gridFor(500, 130, 12, 1.3)).toEqual({ cols: 4, rows: 2 });
  });
});

describe("paginate", () => {
  it("lets icons fill the space beside a small widget", () => {
    const spots = paginate([{ id: "w", w: 2, h: 2 }, icon("a"), icon("b"), icon("c"), icon("d"), icon("e")], 4, 3);
    expect(spots.map(({ id, col, row }) => `${id}@${col},${row}`)).toEqual(["w@0,0", "a@2,0", "b@3,0", "c@2,1", "d@3,1", "e@0,2"]);
  });
  it("starts a new page when nothing fits, and fills a row left free on an earlier page", () => {
    const spots = paginate([{ id: "big", w: 4, h: 2 }, { id: "wide", w: 4, h: 2 }, icon("a")], 4, 3);
    expect(spots.map((s) => [s.id, s.page, s.row])).toEqual([["big", 0, 0], ["wide", 1, 0], ["a", 0, 2]]);
    expect(pageCount(spots)).toBe(2);
  });
  it("starts a page at a hand-placed break, and later items never go back before it", () => {
    const spots = paginate([icon("a"), { ...icon("b"), newPage: true }, icon("c")], 4, 3);
    expect(spots.map((s) => [s.id, s.page])).toEqual([["a", 0], ["b", 1], ["c", 1]]);
  });
  it("clamps items larger than a page and always has one page", () => {
    expect(paginate([{ id: "x", w: 9, h: 9 }], 4, 3)[0]).toMatchObject({ w: 4, h: 3 });
    expect(pageCount([])).toBe(1);
  });
  it("puts pinned items exactly on their cell, gaps included, and fills around them", () => {
    const spots = paginate([icon("a"), icon("b"), icon("c")], 4, 3, { b: { page: 0, col: 3, row: 2 } });
    expect(spots.map(({ id, col, row }) => `${id}@${col},${row}`)).toEqual(["a@0,0", "b@3,2", "c@1,0"]);
  });
  it("ignores pins that no longer fit or are taken, and drops empty pages", () => {
    const spots = paginate([icon("a"), icon("b"), { id: "w", w: 2, h: 2 }], 4, 3, { a: { page: 3, col: 0, row: 0 }, b: { page: 3, col: 0, row: 0 }, w: { page: 0, col: 3, row: 0 } });
    expect(spots.map((s) => [s.id, s.page, s.col, s.row])).toEqual([["a", 1, 0, 0], ["b", 0, 0, 0], ["w", 0, 1, 0]]);
  });
});

describe("dropAt", () => {
  const spots = paginate([icon("a"), icon("b"), icon("c")], 4, 3);
  it("keeps every other item where it shows and leaves gaps", () => {
    expect(dropAt(spots, "a", { page: 0, col: 2, row: 2 })).toEqual({ a: { page: 0, col: 2, row: 2 }, b: { page: 0, col: 1, row: 0 }, c: { page: 0, col: 2, row: 0 } });
  });
  it("swaps with an icon it lands on", () => {
    const pins = dropAt(spots, "a", { page: 0, col: 2, row: 0 });
    expect(pins.c).toEqual({ page: 0, col: 0, row: 0 });
    expect(paginate([icon("a"), icon("b"), icon("c")], 4, 3, pins).map(({ id, col }) => `${id}@${col}`)).toEqual(["a@2", "b@1", "c@0"]);
  });
  it("sends a bigger item it lands on to the first free spot", () => {
    const withWidget = paginate([icon("a"), { id: "w", w: 2, h: 2 }], 4, 3);
    expect(dropAt(withWidget, "a", { page: 0, col: 1, row: 0 }).w).toBeUndefined();
  });
});
