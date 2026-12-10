import { describe, expect, it } from "vitest";
import { areaPath, lastPoint, smoothPath, sparklinePath } from "./path";

describe("sparklinePath", () => {
  it("maps values onto the box, max at the top", () => {
    expect(sparklinePath([0, 5, 10], 100, 20, 10)).toBe("M0.0 20.0 L50.0 10.0 L100.0 0.0");
  });

  it("is empty for fewer than two values and safe with a zero max", () => {
    expect(sparklinePath([3], 100, 20, 10)).toBe("");
    expect(sparklinePath([0, 0], 10, 10, 0)).toBe("M0.0 10.0 L10.0 10.0");
  });
});

describe("smoothPath and areaPath", () => {
  it("curves through every reading without overshooting", () => {
    expect(smoothPath([0, 10], 100, 20, 10)).toBe("M0.0 20.0 C50.0 20.0 50.0 0.0 100.0 0.0");
    expect(smoothPath([1], 100, 20, 10)).toBe("");
  });

  it("closes the area along the bottom", () => {
    expect(areaPath([0, 10], 100, 20, 10)).toBe("M0.0 20.0 C50.0 20.0 50.0 0.0 100.0 0.0 L100.0 20.0 L0.0 20.0 Z");
    expect(areaPath([], 100, 20, 10)).toBe("");
  });

  it("finds the newest point", () => {
    expect(lastPoint([0, 5], 100, 20, 10)).toEqual({ x: 100, y: 10 });
    expect(lastPoint([], 100, 20, 10)).toBeNull();
  });
});
