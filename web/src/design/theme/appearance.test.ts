// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { DEFAULT_APPEARANCE, applyAppearance, chooseAppearance, parseAppearance, setAppearanceChooser } from "./appearance";

describe("parseAppearance", () => {
  it("keeps known values", () => {
    expect(parseAppearance('{"theme":"dark","accent":"green","reduceTransparency":true,"dockMagnification":false}')).toEqual({
      theme: "dark",
      accent: "green",
      reduceTransparency: true,
      dockMagnification: false,
    });
  });

  it("replaces unknown or missing values with the defaults", () => {
    expect(parseAppearance('{"theme":"sepia","reduceTransparency":"yes"}')).toEqual(DEFAULT_APPEARANCE);
    expect(parseAppearance(null)).toEqual(DEFAULT_APPEARANCE);
    expect(parseAppearance("not json")).toEqual(DEFAULT_APPEARANCE);
  });
});

describe("applyAppearance", () => {
  it("sets attributes only for non-default values", () => {
    const root = document.createElement("html");
    applyAppearance(root, { theme: "dark", accent: "pink", reduceTransparency: true, dockMagnification: false });
    expect({ ...root.dataset }).toEqual({ theme: "dark", accent: "pink", transparency: "reduced", dockMagnification: "off" });
    applyAppearance(root, DEFAULT_APPEARANCE);
    expect({ ...root.dataset }).toEqual({});
  });
});

describe("chooseAppearance", () => {
  it("goes through the chooser the app installed", () => {
    const seen: unknown[] = [];
    setAppearanceChooser((change) => seen.push(change));
    chooseAppearance({ accent: "pink" });
    expect(seen).toEqual([{ accent: "pink" }]);
    setAppearanceChooser(() => {});
  });
});
