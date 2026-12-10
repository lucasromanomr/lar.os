import { describe, expect, it } from "vitest";
import { CORNER, EDGE, GAP, unsnapRect, zoneAt, zoneForArrow, zoneRect } from "./snap";

const bounds = { width: 1200, height: 800 };

describe("zoneAt", () => {
  it("is empty away from the edges", () => {
    expect(zoneAt(600, 400, bounds)).toBeNull();
    expect(zoneAt(EDGE + 1, 400, bounds)).toBeNull();
  });

  it("maps the edges to halves and maximize", () => {
    expect(zoneAt(0, 400, bounds)).toBe("left");
    expect(zoneAt(1200, 400, bounds)).toBe("right");
    expect(zoneAt(600, 0, bounds)).toBe("maximize");
  });

  it("maps the corner areas of the side edges to quarters", () => {
    expect(zoneAt(0, 0, bounds)).toBe("top-left");
    expect(zoneAt(0, CORNER, bounds)).toBe("top-left");
    expect(zoneAt(1199, 799, bounds)).toBe("bottom-right");
    expect(zoneAt(1200, 800 - CORNER, bounds)).toBe("bottom-right");
  });
});

describe("zoneRect", () => {
  it("fills the workspace minus the gap when maximized", () => {
    expect(zoneRect("maximize", bounds)).toEqual({ x: GAP, y: GAP, w: 1200 - 2 * GAP, h: 800 - 2 * GAP });
  });

  it("splits halves with a gap between them", () => {
    const left = zoneRect("left", bounds);
    const right = zoneRect("right", bounds);
    expect(left.w).toBe(right.w);
    expect(right.x - (left.x + left.w)).toBe(GAP);
    expect(right.x + right.w).toBe(1200 - GAP);
  });

  it("stacks quarters with a gap", () => {
    const top = zoneRect("top-left", bounds);
    const bottom = zoneRect("bottom-left", bounds);
    expect(bottom.y - (top.y + top.h)).toBe(GAP);
    expect(bottom.y + bottom.h).toBe(800 - GAP);
  });
});

describe("unsnapRect", () => {
  it("restores the old size and keeps the pointer at the same share of the width", () => {
    const snapped = { x: 0, y: 8, w: 600, h: 784 };
    const restore = { x: 300, y: 100, w: 400, h: 300 };
    expect(unsnapRect(snapped, restore, 150)).toEqual({ x: 50, y: 8, w: 400, h: 300 });
  });
});

describe("zoneForArrow", () => {
  it("moves between halves, quarters and maximize", () => {
    expect(zoneForArrow(null, "left")).toBe("left");
    expect(zoneForArrow(null, "up")).toBe("maximize");
    expect(zoneForArrow("left", "up")).toBe("top-left");
    expect(zoneForArrow("right", "down")).toBe("bottom-right");
    expect(zoneForArrow("maximize", "down")).toBeNull();
  });
});
