import { describe, expect, it } from "vitest";
import { barPercents, labelStep, showsLabel } from "./scale";

describe("barPercents", () => {
  it("scales to the tallest bar", () => {
    expect(barPercents([1, 2, 4])).toEqual([25, 50, 100]);
  });

  it("is all zero for empty or zero data and ignores bad numbers", () => {
    expect(barPercents([0, 0])).toEqual([0, 0]);
    expect(barPercents([])).toEqual([]);
    expect(barPercents([Number.NaN, 2, -1])).toEqual([0, 100, 0]);
  });
});

describe("labels", () => {
  it("labels every bar up to twelve, then about six", () => {
    expect(labelStep(7)).toBe(1);
    expect(labelStep(12)).toBe(1);
    expect(labelStep(24)).toBe(4);
    expect(labelStep(30)).toBe(5);
  });

  it("always labels the newest bar", () => {
    expect(showsLabel(23, 24)).toBe(true);
    expect(showsLabel(22, 24)).toBe(false);
    expect(showsLabel(19, 24)).toBe(true);
  });
});
