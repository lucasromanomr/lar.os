// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { applyTint, averageColor } from "./wallpaperTint";

describe("wallpaper tint", () => {
  it("averages opaque pixels only", () => {
    const pixels = [200, 100, 0, 255, 0, 100, 200, 255, 9, 9, 9, 0];
    expect(averageColor(pixels)).toBe("rgb(100 100 100)");
    expect(averageColor([1, 2, 3, 0])).toBeNull();
  });

  it("sets the page colour and theme-color, and restores them", () => {
    document.head.innerHTML = '<meta name="theme-color" content="#111">';
    const root = document.documentElement;
    applyTint(root, "rgb(1 2 3)");
    expect(root.style.getPropertyValue("--wallpaper-tint")).toBe("rgb(1 2 3)");
    expect(document.querySelector("meta")?.content).toBe("rgb(1 2 3)");
    applyTint(root, null);
    expect(root.style.getPropertyValue("--wallpaper-tint")).toBe("");
    expect(document.querySelector("meta")?.content).toBe("#111");
  });
});
