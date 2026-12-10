import { describe, expect, it } from "vitest";
import { magnify, restingCenters } from "./magnify";

describe("restingCenters", () => {
  it("lays items out left to right with the gap", () => {
    expect(restingCenters([50, 50, 10], 4)).toEqual([25, 79, 113]);
  });
});

describe("magnify", () => {
  const centers = [0, 50, 100, 150, 200];

  it("is flat without a pointer", () => {
    expect(magnify(centers, null)).toEqual([1, 1, 1, 1, 1]);
  });

  it("peaks under the pointer and falls off symmetrically", () => {
    const s = magnify(centers, 100, 2, 120);
    expect(s[2]).toBe(2);
    expect(s[1]).toBeCloseTo(s[3]!);
    expect(s[1]!).toBeLessThan(2);
    expect(s[1]!).toBeGreaterThan(s[0]!);
  });

  it("leaves far items alone", () => {
    expect(magnify([0, 1000], 0, 2, 120)[1]).toBe(1);
  });
});
