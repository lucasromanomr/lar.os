import { describe, expect, it } from "vitest";
import { concentricRadius, estimateDisplayRadius } from "./displayCorners";

describe("estimateDisplayRadius", () => {
  it("is 0 with a mouse or without a home indicator", () => {
    expect(estimateDisplayRadius({ coarse: false, insets: [0, 0, 20, 0], shortSide: 834 })).toBe(0);
    expect(estimateDisplayRadius({ coarse: true, insets: [0, 0, 0, 0], shortSide: 375 })).toBe(0);
  });
  it("tells a phone from a tablet", () => {
    expect(estimateDisplayRadius({ coarse: true, insets: [59, 0, 34, 0], shortSide: 393 })).toBe(50);
    expect(estimateDisplayRadius({ coarse: true, insets: [24, 0, 20, 0], shortSide: 834 })).toBe(18);
  });
});

describe("concentricRadius", () => {
  it("follows the screen corner, never tighter than a small corner", () => {
    expect(concentricRadius(50, 8)).toBe(42);
    expect(concentricRadius(18, 8)).toBe(10);
    expect(concentricRadius(12, 8)).toBe(10);
  });
});
