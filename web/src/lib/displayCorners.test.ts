import { describe, expect, it } from "vitest";
import { WINDOW_RADIUS, cornerGap, estimateDisplayRadius } from "./displayCorners";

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

describe("cornerGap", () => {
  it("leaves room only where the screen is rounder than a window", () => {
    expect(cornerGap(0)).toBe(0);
    expect(cornerGap(18)).toBe(0);
    expect(cornerGap(WINDOW_RADIUS)).toBe(0);
    expect(cornerGap(50)).toBe(7);
  });
  it("keeps the window's corner inside the screen's curve along the diagonal", () => {
    const outer = 50;
    const gap = cornerGap(outer);
    // Distance from the screen arc's centre to the window corner's outermost point.
    const point = gap + WINDOW_RADIUS * (1 - Math.SQRT1_2);
    expect(Math.SQRT2 * (outer - point)).toBeLessThanOrEqual(outer);
  });
});
