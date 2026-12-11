// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { applyScreenGap, screenGap, type ScreenWindow } from "./screenGap";

function win(over: Partial<ScreenWindow> & { orientation?: string } = {}): ScreenWindow {
  const { orientation, ...rest } = over;
  return {
    innerWidth: 430,
    innerHeight: 932,
    screen: { width: 430, height: 932, ...(orientation ? { orientation: { type: orientation } } : {}) },
    navigator: { standalone: true },
    ...rest,
  };
}

describe("screenGap", () => {
  it("is 0 when the layout fills the screen", () => {
    expect(screenGap(win())).toBe(0);
  });

  it("measures a layout a status bar short", () => {
    expect(screenGap(win({ innerHeight: 873 }))).toBe(59);
  });

  it("measures a short layout in landscape, where iOS keeps the screen size upright", () => {
    expect(screenGap(win({ innerWidth: 932, innerHeight: 371, orientation: "landscape-primary" }))).toBe(59);
  });

  it("measures a large shortfall upright from the screen orientation", () => {
    expect(screenGap(win({ innerHeight: 700, orientation: "portrait-primary" }))).toBe(232);
  });

  it("ignores a shortfall over half the screen as a bad reading", () => {
    expect(screenGap(win({ innerHeight: 400, orientation: "portrait-primary" }))).toBe(0);
  });

  it("ignores browsers and Android, which don't set navigator.standalone", () => {
    expect(screenGap(win({ innerHeight: 873, navigator: {} }))).toBe(0);
  });

  it("ignores windows narrower than the screen (Split View, Stage Manager)", () => {
    expect(screenGap(win({ innerWidth: 320, innerHeight: 873 }))).toBe(0);
  });

  it("ignores a one-pixel rounding difference", () => {
    expect(screenGap(win({ innerHeight: 931 }))).toBe(0);
  });
});

describe("applyScreenGap", () => {
  it("sets and clears --screen-gap on the root", () => {
    const root = document.documentElement;
    const fake = (innerHeight: number) =>
      ({ ...win({ innerHeight }), document } as unknown as Window);
    expect(applyScreenGap(fake(873))).toBe(59);
    expect(root.style.getPropertyValue("--screen-gap")).toBe("59px");
    expect(applyScreenGap(fake(932))).toBe(0);
    expect(root.style.getPropertyValue("--screen-gap")).toBe("");
  });
});
