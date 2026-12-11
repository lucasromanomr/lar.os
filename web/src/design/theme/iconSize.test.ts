// @vitest-environment happy-dom
import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it } from "vitest";
import { ICON_SCALE, ICON_SIZES, ICON_SIZE_ORDER, applyDockIconSize, applyIconSize, parseIconSize } from "./iconSize";

describe("icon size", () => {
  afterEach(() => localStorage.clear());

  it("reads a stored value, anything unknown is medium", () => {
    expect(parseIconSize("xlarge")).toBe("xlarge");
    expect(parseIconSize("huge")).toBe("medium");
    expect(parseIconSize(null)).toBe("medium");
  });

  it("marks <html> only for sizes other than medium", () => {
    const root = document.createElement("html");
    applyIconSize(root, "small");
    expect(root.dataset.iconSize).toBe("small");
    applyIconSize(root, "medium");
    expect(root.dataset.iconSize).toBeUndefined();
  });

  it("keeps the Dock's size apart from the desktop's", () => {
    const root = document.createElement("html");
    applyDockIconSize(root, "xlarge");
    applyIconSize(root, "xsmall");
    expect(root.dataset.dockIconSize).toBe("xlarge");
    expect(root.dataset.iconSize).toBe("xsmall");
  });

  it("lists every size once, largest to smallest, with the scales the CSS uses", () => {
    expect([...ICON_SIZE_ORDER].sort()).toEqual([...ICON_SIZES].sort());
    const scales = ICON_SIZE_ORDER.map((s) => ICON_SCALE[s]);
    expect(scales).toEqual([...scales].sort((a, b) => b - a));
    const css = readFileSync("src/design/tokens/layout.css", "utf8");
    for (const size of ICON_SIZES.filter((s) => s !== "medium")) {
      expect(css).toContain(`[data-icon-size="${size}"] { --icon-scale: ${ICON_SCALE[size]}; }`);
      expect(css).toContain(`[data-dock-icon-size="${size}"] { --dock-icon-scale: ${ICON_SCALE[size]}; }`);
    }
  });
});
