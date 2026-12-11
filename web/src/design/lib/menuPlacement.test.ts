// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { fitMenu, placeMenu, placementOf, pointerPlacement, touchPlacement } from "./menuPlacement";

const phone = { width: 390, height: 844 };

describe("touchPlacement", () => {
  it("puts the menu under an icon near the top, centred on it", () => {
    expect(touchPlacement({ left: 20, top: 100, width: 80, height: 90 }, 50, 140, phone)).toMatchObject({ x: 60, y: 200, side: "bottom", align: "center", lift: true });
  });
  it("puts it above an icon near the bottom", () => {
    expect(touchPlacement({ left: 200, top: 700, width: 80, height: 90 }, 240, 740, phone)).toMatchObject({ x: 240, y: 690, side: "top", align: "center", lift: true });
  });
  it("hangs from the finger on something as tall as the screen, towards the middle", () => {
    const screen = { left: 0, top: 0, width: 390, height: 844 };
    expect(touchPlacement(screen, 100, 700, phone)).toMatchObject({ x: 100, side: "top", lift: false });
    expect(touchPlacement(screen, 100, 200, phone)).toMatchObject({ x: 100, side: "bottom", lift: false });
  });
});

describe("placementOf", () => {
  it("uses the long press's choice, or the pointer for a right-click", () => {
    const held = new MouseEvent("contextmenu", { clientX: 5, clientY: 6 });
    const choice = touchPlacement({ left: 0, top: 0, width: 10, height: 10 }, 5, 6, phone);
    placeMenu(held, choice);
    expect(placementOf(held)).toBe(choice);
    expect(placementOf(new MouseEvent("contextmenu", { clientX: 7, clientY: 8 }))).toEqual(pointerPlacement(7, 8));
  });
});

describe("fitMenu", () => {
  const under = touchPlacement({ left: 20, top: 300, width: 80, height: 90 }, 50, 340, phone);

  it("keeps a menu that fits where it was going", () => {
    expect(fitMenu(under, { width: 250, height: 300 }, phone)).toBe(under);
  });
  it("moves it to the other side when only that side holds it", () => {
    // Placed by hand: touchPlacement already prefers the roomier side.
    const low = { x: 50, y: 610, side: "bottom" as const, align: "center" as const, lift: true, anchor: { top: 490, bottom: 610 } };
    expect(fitMenu(low, { width: 250, height: 400 }, phone)).toMatchObject({ side: "top", y: 490 });
  });
  it("opens beside the press, over the whole height, when neither side holds it", () => {
    expect(fitMenu(under, { width: 250, height: 600 }, phone)).toMatchObject({ side: "right", align: "center", offset: 0 });
    const right = touchPlacement({ left: 280, top: 300, width: 80, height: 90 }, 300, 340, phone);
    expect(fitMenu(right, { width: 250, height: 600 }, phone).offset).toBe(390 - 12 - 250 - 24 - 320);
  });
  it("leaves mouse menus alone: they already slide over the whole height", () => {
    const mouse = pointerPlacement(10, 800);
    expect(fitMenu(mouse, { width: 250, height: 900 }, phone)).toBe(mouse);
  });
});
