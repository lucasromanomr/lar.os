import { describe, expect, it } from "vitest";
import {
  KEEP_VISIBLE,
  MIN_H,
  MIN_W,
  TITLE_H,
  clampAll,
  clampRect,
  closeWindow,
  emptyWm,
  focusWindow,
  minimizeWindow,
  openWindow,
  resizeRect,
  setWindowRect,
  toggleMaximize,
  topWindow,
} from "./windows";

const bounds = { width: 1440, height: 800 };

describe("openWindow", () => {
  it("adds a visible window on top", () => {
    const s = openWindow(emptyWm, "monitor", bounds);
    expect(s.windows).toHaveLength(1);
    expect(topWindow(s)?.id).toBe("monitor");
    expect(s.windows[0]).toMatchObject({ minimized: false, maximized: false });
  });

  it("cascades new windows", () => {
    const s = openWindow(openWindow(emptyWm, "a", bounds), "b", bounds);
    expect(s.windows[1]!.x).toBeGreaterThan(s.windows[0]!.x);
    expect(s.windows[1]!.y).toBeGreaterThan(s.windows[0]!.y);
  });

  it("uses saved geometry, clamped to the screen", () => {
    const s = openWindow(emptyWm, "a", bounds, { x: 5000, y: -50, w: 500, h: 400, maximized: true });
    expect(s.windows[0]).toMatchObject({ x: bounds.width - KEEP_VISIBLE, y: 0, w: 500, h: 400, maximized: true });
  });

  it("restores and raises an already open window instead of duplicating it", () => {
    let s = openWindow(openWindow(emptyWm, "a", bounds), "b", bounds);
    s = minimizeWindow(s, "a");
    s = openWindow(s, "a", bounds);
    expect(s.windows).toHaveLength(2);
    expect(topWindow(s)?.id).toBe("a");
    expect(s.windows.find((w) => w.id === "a")?.minimized).toBe(false);
  });
});

describe("focus and z-order", () => {
  it("brings the focused window to the front", () => {
    let s = openWindow(openWindow(openWindow(emptyWm, "a", bounds), "b", bounds), "c", bounds);
    expect(topWindow(s)?.id).toBe("c");
    s = focusWindow(s, "a");
    expect(topWindow(s)?.id).toBe("a");
    const z = Object.fromEntries(s.windows.map((w) => [w.id, w.z]));
    expect(z.a).toBeGreaterThan(z.c!);
    expect(z.c).toBeGreaterThan(z.b!);
  });

  it("does nothing when the window is already on top", () => {
    const s = openWindow(emptyWm, "a", bounds);
    expect(focusWindow(s, "a")).toBe(s);
  });

  it("ignores unknown ids", () => {
    const s = openWindow(emptyWm, "a", bounds);
    expect(focusWindow(s, "nope")).toBe(s);
  });
});

describe("minimise, maximise, close", () => {
  it("minimising hands focus to the next window", () => {
    let s = openWindow(openWindow(emptyWm, "a", bounds), "b", bounds);
    s = minimizeWindow(s, "b");
    expect(topWindow(s)?.id).toBe("a");
    s = minimizeWindow(s, "a");
    expect(topWindow(s)).toBeUndefined();
  });

  it("maximise toggles, keeps the restore rectangle and raises", () => {
    let s = openWindow(openWindow(emptyWm, "a", bounds), "b", bounds);
    const before = s.windows[0]!;
    s = toggleMaximize(s, "a");
    expect(s.windows[0]).toMatchObject({ maximized: true, x: before.x, w: before.w });
    expect(topWindow(s)?.id).toBe("a");
    s = toggleMaximize(s, "a");
    expect(s.windows[0]!.maximized).toBe(false);
  });

  it("close removes the window", () => {
    const s = closeWindow(openWindow(emptyWm, "a", bounds), "a");
    expect(s.windows).toEqual([]);
  });
});

describe("clamping", () => {
  it("keeps the title bar on screen and part of the window visible", () => {
    expect(clampRect({ x: -2000, y: 5000, w: 600, h: 400 }, bounds)).toEqual({
      x: KEEP_VISIBLE - 600,
      y: bounds.height - TITLE_H,
      w: 600,
      h: 400,
    });
  });

  it("enforces minimum size but never more than the screen", () => {
    expect(clampRect({ x: 0, y: 0, w: 10, h: 10 }, bounds)).toMatchObject({ w: MIN_W, h: MIN_H });
    expect(clampRect({ x: 0, y: 0, w: 5000, h: 5000 }, bounds)).toMatchObject({ w: 1440, h: 800 });
    expect(clampRect({ x: 0, y: 0, w: 10, h: 10 }, { width: 200, height: 100 })).toMatchObject({ w: 200, h: 100 });
  });

  it("setWindowRect clamps", () => {
    const s = setWindowRect(openWindow(emptyWm, "a", bounds), "a", { x: 0, y: -100, w: 400, h: 300 }, bounds);
    expect(s.windows[0]).toMatchObject({ x: 0, y: 0, w: 400, h: 300 });
  });

  it("clampAll pulls windows back after the viewport shrinks", () => {
    let s = openWindow(emptyWm, "a", bounds, { x: 1300, y: 700, w: 900, h: 600, maximized: false });
    s = clampAll(s, { width: 800, height: 500 });
    expect(s.windows[0]).toMatchObject({ x: 800 - KEEP_VISIBLE, y: 500 - TITLE_H, w: 800, h: 500 });
  });
});

describe("resizeRect", () => {
  const start = { x: 100, y: 100, w: 600, h: 400 };

  it("grows from the south-east corner", () => {
    expect(resizeRect(start, "se", 50, 30)).toEqual({ x: 100, y: 100, w: 650, h: 430 });
  });

  it("moves the origin when dragging north or west", () => {
    expect(resizeRect(start, "nw", -20, -10)).toEqual({ x: 80, y: 90, w: 620, h: 410 });
  });

  it("stops at the minimum size and keeps the opposite edge fixed", () => {
    const r = resizeRect(start, "w", 1000, 0);
    expect(r.w).toBe(MIN_W);
    expect(r.x + r.w).toBe(start.x + start.w);
    expect(resizeRect(start, "n", 0, 1000).h).toBe(MIN_H);
  });
});
