import { describe, expect, it } from "vitest";
import { DEFAULT_APPEARANCE, parseAppearance } from "./appearance";

describe("parseAppearance", () => {
  it("keeps known values", () => {
    expect(parseAppearance('{"theme":"dark","accent":"green"}')).toEqual({ theme: "dark", accent: "green" });
  });

  it("replaces unknown or missing values with the defaults", () => {
    expect(parseAppearance('{"theme":"sepia"}')).toEqual(DEFAULT_APPEARANCE);
    expect(parseAppearance(null)).toEqual(DEFAULT_APPEARANCE);
    expect(parseAppearance("not json")).toEqual(DEFAULT_APPEARANCE);
  });
});
