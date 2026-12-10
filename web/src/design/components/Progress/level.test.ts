import { describe, expect, it } from "vitest";
import { clampPercent, usageLevel } from "./level";

describe("usageLevel", () => {
  it("bands at 80 and 90", () => {
    expect(usageLevel(79.9)).toBe("normal");
    expect(usageLevel(80)).toBe("warning");
    expect(usageLevel(90)).toBe("critical");
  });
});

describe("clampPercent", () => {
  it("keeps the value inside 0-100", () => {
    expect(clampPercent(-5)).toBe(0);
    expect(clampPercent(140)).toBe(100);
    expect(clampPercent(Number.NaN)).toBe(0);
    expect(clampPercent(42)).toBe(42);
  });
});
