import { describe, expect, it } from "vitest";
import { DESKTOP_QUERY, wantsDesktop } from "./desktopQuery";

// Page sizes in CSS px of a touch screen, upright; each is checked turned sideways too. Browser
// bars are taken off where they apply. The same list is in docs/features/web-shell.md.
const devices: [string, number, number, boolean][] = [
  ["iPhone SE", 375, 667, false],
  ["iPhone 15", 393, 852, false],
  ["iPhone 15 Pro Max", 430, 932, false],
  ["Galaxy Z Fold, cover screen", 344, 882, false],
  ["Surface Duo, one screen", 540, 720, false],
  ["Surface Duo, both screens", 1114, 720, true],
  ["Galaxy Z Fold, opened", 690, 830, true],
  ["Pixel Fold, opened", 701, 841, true],
  ["iPad mini", 744, 1133, true],
  ["iPad mini in Safari", 744, 1063, true],
  ["iPad Air 11", 820, 1180, true],
  ["iPad Pro 13", 1032, 1376, true],
  ["iPad in a narrow split view", 507, 820, false],
];

describe("wantsDesktop on touch", () => {
  it.each(devices)("%s", (_name, width, height, desktop) => {
    expect(wantsDesktop(width, height, false)).toBe(desktop);
    expect(wantsDesktop(height, width, false)).toBe(desktop);
  });
});

describe("wantsDesktop with a mouse", () => {
  it("gives windows from 900 px wide, or from 600 px on both sides", () => {
    expect(wantsDesktop(900, 500, true)).toBe(true);
    expect(wantsDesktop(640, 640, true)).toBe(true);
    expect(wantsDesktop(899, 560, true)).toBe(false);
  });
  it("is the rule the media query states", () => {
    expect(DESKTOP_QUERY).toBe("(min-width: 900px) and (pointer: fine), (min-width: 600px) and (min-height: 600px)");
  });
});
