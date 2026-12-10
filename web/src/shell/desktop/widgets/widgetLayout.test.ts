import { describe, expect, it } from "vitest";
import { WIDGETS, defaultSpot, fit, widgetSpots } from "./widgetLayout";

describe("widget layout", () => {
  it("defaults to a column at the top right that does not overlap", () => {
    const boxes = widgetSpots(new Map(), 1440, 900).map(({ spot, size }) => ({ ...spot, ...size }));
    expect(boxes).toHaveLength(WIDGETS.length);
    expect(Math.max(...boxes.map((b) => b.x + b.w))).toBeGreaterThan(1440 - 24 - 8);
    for (const a of boxes) {
      expect(a.x + a.w).toBeLessThanOrEqual(1440 - 24);
      for (const b of boxes) {
        if (a === b) continue;
        const overlap = a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        expect(overlap).toBe(false);
      }
    }
  });

  it("keeps a saved spot, snapped and inside the screen", () => {
    const spots = widgetSpots(new Map([["widget:uptime", { x: 101, y: 203 }]]), 1440, 900);
    expect(spots.find((w) => w.id === "widget:uptime")?.spot).toEqual({ x: 104, y: 200 });
    expect(fit({ x: 5000, y: 5000 }, { w: 168, h: 168 }, 1440, 900)).toEqual({ x: 1264, y: 724 });
    expect(fit({ x: -50, y: -50 }, { w: 168, h: 168 }, 1440, 900)).toEqual({ x: 8, y: 8 });
  });

  it("follows the right edge on another screen width", () => {
    const x = defaultSpot("widget:storage", 1200).x;
    expect(x % 8).toBe(0);
    expect(1200 - 24 - 352 - x).toBeLessThan(8);
  });
});
