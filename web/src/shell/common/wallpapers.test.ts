import { existsSync } from "node:fs";
import { describe, expect, it } from "vitest";
import en from "@/i18n/en.json";
import { CATEGORIES, WALLPAPERS, fullUrl, sameWallpaper, thumbUrl, wallpaperImage } from "./wallpapers";

describe("wallpapers", () => {
  it("ships both files and a name for every built-in", () => {
    for (const w of WALLPAPERS) {
      expect(w.name in en).toBe(true);
      expect(existsSync(`public${thumbUrl(w.id)}`)).toBe(true);
      for (const dark of [false, true]) {
        const image = wallpaperImage({ kind: "builtin", id: w.id }, null, dark) ?? "/wallpapers/lar-day.svg";
        expect(existsSync(`public${image}`)).toBe(true);
      }
    }
    for (const category of CATEGORIES) expect(WALLPAPERS.some((w) => w.category === category)).toBe(true);
    expect(WALLPAPERS.filter((w) => w.tone === "light").length).toBeGreaterThanOrEqual(3);
    expect(WALLPAPERS.filter((w) => w.tone === "dark").length).toBeGreaterThanOrEqual(3);
  });

  it("lists the wallpapers in picker order, so the preview steps through them as shown", () => {
    const order = WALLPAPERS.map((w) => CATEGORIES.indexOf(w.category));
    expect(order).toEqual([...order].sort((a, b) => a - b));
    expect(new Set(WALLPAPERS.map((w) => w.id)).size).toBe(WALLPAPERS.length);
  });

  it("previews the full image, the theme's version of a pair", () => {
    expect(fullUrl("default", false)).toBe("/wallpapers/lar-day.svg");
    expect(fullUrl("default", true)).toBe("/wallpapers/lar-night.svg");
    expect(fullUrl("prism", true)).toBe("/wallpapers/prism-dark.svg");
    expect(fullUrl("aurora-green", false)).toBe("/wallpapers/aurora-green.webp");
  });

  it("paints the default and unknown ids with the CSS pair", () => {
    expect(wallpaperImage({ kind: "builtin", id: "default" }, null)).toBeNull();
    expect(wallpaperImage({ kind: "builtin", id: "gone-in-v2" }, null)).toBeNull();
    expect(wallpaperImage({ kind: "builtin", id: "aurora-green" }, null)).toBe("/wallpapers/aurora-green.webp");
  });

  it("picks the theme's version of an abstract pair", () => {
    expect(wallpaperImage({ kind: "builtin", id: "prism" }, null, false)).toBe("/wallpapers/prism-light.svg");
    expect(wallpaperImage({ kind: "builtin", id: "prism" }, null, true)).toBe("/wallpapers/prism-dark.svg");
  });

  it("uses the upload's URL, or the default when there is none yet", () => {
    expect(wallpaperImage({ kind: "custom" }, "blob:x")).toBe("blob:x");
    expect(wallpaperImage({ kind: "custom" }, null)).toBeNull();
  });

  it("compares choices", () => {
    expect(sameWallpaper({ kind: "custom" }, { kind: "custom" })).toBe(true);
    expect(sameWallpaper({ kind: "builtin", id: "a" }, { kind: "builtin", id: "a" })).toBe(true);
    expect(sameWallpaper({ kind: "builtin", id: "a" }, { kind: "custom" })).toBe(false);
  });
});
