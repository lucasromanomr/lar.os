import { describe, expect, it } from "vitest";
import { snapRect } from "./geometry";
import {
  clampAll,
  closeWindow,
  emptyWm,
  focusWindow,
  minimizeWindow,
  openWindow,
  parseSaved,
  setWindowRect,
  shownRect,
  snapWindow,
  toggleZoom,
  topWindow,
} from "./windows";

const area = { width: 1440, height: 800 };
const opts = { size: { w: 900, h: 600 } };

describe("openWindow", () => {
  it("adds a visible window on top", () => {
    const s = openWindow(emptyWm, "monitor", area, opts);
    expect(s.windows).toHaveLength(1);
    expect(topWindow(s)?.id).toBe("monitor");
    expect(s.windows[0]).toMatchObject({ minimized: false, snap: null, w: 900, h: 600 });
  });

  it("cascades new windows", () => {
    const s = openWindow(openWindow(emptyWm, "a", area, opts), "b", area, opts);
    expect(s.windows[1]!.x).toBeGreaterThan(s.windows[0]!.x);
    expect(s.windows[1]!.y).toBeGreaterThan(s.windows[0]!.y);
  });

  it("uses saved geometry, clamped to the screen, with its snap zone", () => {
    const s = openWindow(emptyWm, "a", area, { ...opts, saved: { x: 5000, y: -50, w: 500, h: 400, snap: "left" } });
    expect(s.windows[0]).toMatchObject({ y: 0, w: 500, h: 400, snap: "left" });
  });

  it("restores and raises an already open window instead of duplicating it", () => {
    let s = openWindow(openWindow(emptyWm, "a", area, opts), "b", area, opts);
    s = minimizeWindow(s, "a");
    s = openWindow(s, "a", area, opts);
    expect(s.windows).toHaveLength(2);
    expect(topWindow(s)?.id).toBe("a");
    expect(s.windows.find((w) => w.id === "a")?.minimized).toBe(false);
  });
});

describe("parseSaved", () => {
  it("reads the current format", () => {
    expect(parseSaved({ x: 1, y: 2, w: 3, h: 4, snap: "right" })).toEqual({ x: 1, y: 2, w: 3, h: 4, snap: "right" });
  });

  it("turns the old maximized flag into the fill zone", () => {
    expect(parseSaved({ x: 1, y: 2, w: 3, h: 4, maximized: true })?.snap).toBe("fill");
  });

  it("drops malformed values", () => {
    expect(parseSaved(null)).toBeUndefined();
    expect(parseSaved({ x: "1", y: 2, w: 3, h: 4 })).toBeUndefined();
    expect(parseSaved({ x: 1, y: 2, w: 3, h: 4, snap: "nowhere" })?.snap).toBeNull();
  });
});

describe("focus and z-order", () => {
  it("brings the focused window to the front", () => {
    let s = openWindow(openWindow(openWindow(emptyWm, "a", area, opts), "b", area, opts), "c", area, opts);
    expect(topWindow(s)?.id).toBe("c");
    s = focusWindow(s, "a");
    expect(topWindow(s)?.id).toBe("a");
    const z = Object.fromEntries(s.windows.map((w) => [w.id, w.z]));
    expect(z.a).toBeGreaterThan(z.c!);
    expect(z.c).toBeGreaterThan(z.b!);
  });

  it("does nothing when the window is already on top or unknown", () => {
    const s = openWindow(emptyWm, "a", area, opts);
    expect(focusWindow(s, "a")).toBe(s);
    expect(focusWindow(s, "nope")).toBe(s);
  });
});

describe("minimise, snap, close", () => {
  it("minimising hands focus to the next window", () => {
    let s = openWindow(openWindow(emptyWm, "a", area, opts), "b", area, opts);
    s = minimizeWindow(s, "b");
    expect(topWindow(s)?.id).toBe("a");
    s = minimizeWindow(s, "a");
    expect(topWindow(s)).toBeUndefined();
  });

  it("zoom toggles the fill zone, keeps the free geometry and raises", () => {
    let s = openWindow(openWindow(emptyWm, "a", area, opts), "b", area, opts);
    const before = s.windows[0]!;
    s = toggleZoom(s, "a");
    expect(s.windows[0]).toMatchObject({ snap: "fill", x: before.x, w: before.w });
    expect(shownRect(s.windows[0]!, area)).toEqual(snapRect("fill", area));
    expect(topWindow(s)?.id).toBe("a");
    s = toggleZoom(s, "a");
    expect(s.windows[0]!.snap).toBeNull();
    expect(shownRect(s.windows[0]!, area)).toMatchObject({ x: before.x, w: before.w });
  });

  it("moving a snapped window takes it out of the zone", () => {
    let s = snapWindow(openWindow(emptyWm, "a", area, opts), "a", "left");
    s = setWindowRect(s, "a", { x: 10, y: -100, w: 400, h: 300 }, area);
    expect(s.windows[0]).toMatchObject({ x: 10, y: 0, w: 400, h: 300, snap: null });
  });

  it("close removes the window", () => {
    expect(closeWindow(openWindow(emptyWm, "a", area, opts), "a", ).windows).toEqual([]);
  });

  it("clampAll pulls windows back after the viewport shrinks", () => {
    let s = openWindow(emptyWm, "a", area, { ...opts, saved: { x: 1300, y: 700, w: 900, h: 600, snap: null } });
    s = clampAll(s, { width: 800, height: 500 });
    expect(s.windows[0]).toMatchObject({ w: 800, h: 500 });
    expect(s.windows[0]!.x).toBeLessThanOrEqual(800 - 96);
  });
});
