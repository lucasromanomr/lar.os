import { describe, expect, it } from "vitest";
import { normalizeTags, tagState, toggleTag } from "./tags";

describe("tags", () => {
  it("keeps display order and drops unknown colours", () => {
    expect(normalizeTags(["blue", "pink", "red", "blue"])).toEqual(["red", "blue"]);
  });

  it("switches one colour", () => {
    expect(toggleTag(["blue"], "red")).toEqual(["red", "blue"]);
    expect(toggleTag(["red", "blue"], "red")).toEqual(["blue"]);
  });

  it("tells the shared state of a selection", () => {
    expect(tagState([["red"], ["red", "blue"]], "red")).toBe("on");
    expect(tagState([["red"], []], "red")).toBe("mixed");
    expect(tagState([[], []], "red")).toBe("off");
  });
});
