import { describe, expect, it } from "vitest";
import { sparklinePath } from "./path";

describe("sparklinePath", () => {
  it("maps values onto the box, max at the top", () => {
    expect(sparklinePath([0, 5, 10], 100, 20, 10)).toBe("M0.0 20.0 L50.0 10.0 L100.0 0.0");
  });

  it("is empty for fewer than two values and safe with a zero max", () => {
    expect(sparklinePath([3], 100, 20, 10)).toBe("");
    expect(sparklinePath([0, 0], 10, 10, 0)).toBe("M0.0 10.0 L10.0 10.0");
  });
});
