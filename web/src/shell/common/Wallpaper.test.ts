// @vitest-environment happy-dom
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { showWallpaper } from "./Wallpaper";

// The bug this guards against only shows on a real iPhone or iPad (a bare band under the status
// bar when iOS lays fixed layers out below it), so the test pins the rule that prevents it:
// the picture is the root's own background, which iOS paints under the bars.

// Read from disk: Vitest hands CSS imports over empty. Tests run from web/.
const css = readFileSync("src/shell/common/Wallpaper.css", "utf8");

describe("wallpaper", () => {
  it("is painted by the page root, not by a fixed layer", () => {
    expect(css).toMatch(/:root\[data-wallpaper="custom"\][^{]*\{\s*background: var\(--wallpaper-image\) center \/ cover no-repeat/);
    expect(css).not.toMatch(/position:\s*fixed/);
  });

  it("follows the theme only for the default pair, so Auto in dark mode keeps a chosen photo", () => {
    const selectors = [...css.matchAll(/([^{}]+)\{\s*background: url\("\/wallpapers\/lar-(?:day|night)\.svg/g)].map((m) => m[1] ?? "");
    expect(selectors).toHaveLength(3);
    for (const selector of selectors) expect(selector).toContain('[data-wallpaper="default"]');
  });

  it("marks the root with the picture and clears it", () => {
    const root = document.createElement("html");
    showWallpaper(root, "/w/a.webp");
    expect(root.dataset.wallpaper).toBe("custom");
    expect(root.style.getPropertyValue("--wallpaper-image")).toBe('url("/w/a.webp")');
    showWallpaper(root, null);
    expect(root.dataset.wallpaper).toBe("default");
    expect(root.style.getPropertyValue("--wallpaper-image")).toBe("");
    showWallpaper(root, undefined);
    expect(root.dataset.wallpaper).toBeUndefined();
  });
});
