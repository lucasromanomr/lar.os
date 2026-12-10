import { describe, expect, it } from "vitest";
import { gridFor, pageCount, paginate } from "./pages";

const icon = (id: string) => ({ id, w: 1, h: 1 });

describe("gridFor", () => {
  it("fits an iPhone and an iPad in portrait", () => {
    expect(gridFor(350, 560, 12)).toEqual({ cols: 4, rows: 5 });
    expect(gridFor(724, 900, 12)).toEqual({ cols: 6, rows: 8 });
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
});
