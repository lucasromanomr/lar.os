import { describe, expect, it } from "vitest";
import { cx } from "./cx";

describe("cx", () => {
  it("joins truthy names and drops the rest", () => {
    expect(cx("a", false, "b", undefined, null, "")).toBe("a b");
  });
});
