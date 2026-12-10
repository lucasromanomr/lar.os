import { describe, expect, it } from "vitest";
import { MAX_PLACES, addPlace, movePlace, removePlace, shownPlaces } from "./sidebarPlaces";

describe("sidebar places", () => {
  it("shows the defaults until something is saved", () => {
    expect(shownPlaces(null)).toEqual(["", "Documents", "Downloads", "Media"]);
    expect(shownPlaces([])).toEqual([]);
  });

  it("adds once, removes and respects the limit", () => {
    expect(addPlace(["A"], "B")).toEqual(["A", "B"]);
    expect(addPlace(["A"], "A")).toEqual(["A"]);
    const full = Array.from({ length: MAX_PLACES }, (_, i) => `f${i}`);
    expect(addPlace(full, "x")).toBe(full);
    expect(removePlace(["A", "B"], "A")).toEqual(["B"]);
  });

  it("moves one step and stops at the ends", () => {
    expect(movePlace(["A", "B", "C"], "C", -1)).toEqual(["A", "C", "B"]);
    expect(movePlace(["A", "B", "C"], "A", 1)).toEqual(["B", "A", "C"]);
    const list = ["A", "B"];
    expect(movePlace(list, "A", -1)).toBe(list);
    expect(movePlace(list, "Z", 1)).toBe(list);
  });
});
