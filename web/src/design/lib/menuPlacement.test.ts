// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { placeMenu, placementOf, pointerPlacement, touchPlacement } from "./menuPlacement";

const phone = { width: 390, height: 844 };

describe("touchPlacement", () => {
  it("puts the menu under an icon near the top, centred on it", () => {
    expect(touchPlacement({ left: 20, top: 100, width: 80, height: 90 }, 50, 140, phone)).toEqual({ x: 60, y: 200, side: "bottom", align: "center", lift: true });
  });
  it("puts it above an icon near the bottom", () => {
    expect(touchPlacement({ left: 200, top: 700, width: 80, height: 90 }, 240, 740, phone)).toEqual({ x: 240, y: 690, side: "top", align: "center", lift: true });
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
