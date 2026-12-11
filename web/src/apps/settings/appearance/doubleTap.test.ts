import { describe, expect, it } from "vitest";
import { DOUBLE_TAP_MS, isDoubleTap } from "./doubleTap";

describe("isDoubleTap", () => {
  it("needs a second tap on the same wallpaper soon after the first", () => {
    expect(isDoubleTap(null, "a", 100)).toBe(false);
    expect(isDoubleTap({ id: "a", at: 100 }, "a", 100 + DOUBLE_TAP_MS)).toBe(true);
    expect(isDoubleTap({ id: "a", at: 100 }, "a", 101 + DOUBLE_TAP_MS)).toBe(false);
    expect(isDoubleTap({ id: "a", at: 100 }, "b", 200)).toBe(false);
  });
});
