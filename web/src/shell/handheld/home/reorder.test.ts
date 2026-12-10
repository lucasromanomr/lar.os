import { describe, expect, it } from "vitest";
import { slotAt, slotWhileMoving } from "./reorder";

const box = (left: number, top: number) => ({ left, top, right: left + 50, bottom: top + 50 });
// A 2 x 2 grid with 10 px gaps.
const grid = [box(0, 0), box(60, 0), box(0, 60), box(60, 60)];

describe("slotAt", () => {
  it("finds the slot under the point", () => {
    expect(slotAt(grid, 70, 70)).toBe(3);
    expect(slotAt(grid, 10, 65)).toBe(2);
  });
  it("takes the nearest slot in a gap or outside the grid", () => {
    expect(slotAt(grid, 56, 10)).toBe(1);
    expect(slotAt(grid, -40, 200)).toBe(2);
  });
});

describe("slotWhileMoving", () => {
  it("shifts the items between back when moving forward", () => {
    expect([0, 1, 2, 3].map((i) => slotWhileMoving(i, 0, 2))).toEqual([2, 0, 1, 3]);
  });
  it("shifts them forward when moving back", () => {
    expect([0, 1, 2, 3].map((i) => slotWhileMoving(i, 3, 1))).toEqual([0, 2, 3, 1]);
  });
  it("leaves everything when held over its own slot", () => {
    expect([0, 1, 2].map((i) => slotWhileMoving(i, 1, 1))).toEqual([0, 1, 2]);
  });
});
