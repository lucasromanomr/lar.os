import { describe, expect, it } from "vitest";
import { DESKTOP_QUERY, wantsDesktop } from "./desktopQuery";

// Page sizes in CSS px, with the browser's own bars taken off where they apply.
const touch: [string, number, number, boolean][] = [
  ["iPad 11 in landscape, installed app", 1180, 820, true],
  ["iPad 11 in landscape, Safari with tab and favourites bars", 1180, 690, true],
  ["iPad mini in landscape, Safari", 1133, 690, true],
  ["iPad Pro 13 in portrait", 1032, 1376, true],
  ["foldable opened sideways, Chrome", 1100, 650, true],
  ["iPad 11 in portrait", 820, 1180, false],
  ["iPad in a narrow split view", 678, 820, false],
  ["large iPhone held sideways", 932, 430, false],
  ["phone upright", 430, 932, false],
];

describe("wantsDesktop", () => {
  it.each(touch)("touch: %s", (_name, width, height, desktop) => {
    expect(wantsDesktop(width, height, false)).toBe(desktop);
  });
  it("gives windows to any mouse screen from 900 px wide", () => {
    expect(wantsDesktop(900, 500, true)).toBe(true);
    expect(wantsDesktop(899, 900, true)).toBe(false);
  });
  it("is the rule the media query states", () => {
    expect(DESKTOP_QUERY).toBe("(min-width: 900px) and (pointer: fine), (min-width: 1024px) and (min-height: 600px)");
  });
});
