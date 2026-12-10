import { describe, expect, it } from "vitest";
import { zoneRect } from "./snap";
import {
  closeWindow, emptyWm, focusWindow, geometryOf, minimizeWindow, openWindow, relayout,
  setRect, snapWindow, toggleMaximize, topWindow, unsnapWindow,
} from "./windows";

const bounds = { width: 1200, height: 800 };
const opts = { bounds, preferred: { w: 800, h: 600 } };
const win = (state: ReturnType<typeof openWindow>, id: string) => state.windows.find((w) => w.id === id)!;

describe("opening and focus", () => {
  it("opens once and raises on the second open", () => {
    let s = openWindow(emptyWm, "a", opts);
    s = openWindow(s, "b", opts);
    expect(topWindow(s)?.id).toBe("b");
    s = openWindow(s, "a", opts);
    expect(s.windows).toHaveLength(2);
    expect(topWindow(s)?.id).toBe("a");
  });

  it("un-minimises on focus and skips minimised windows as top", () => {
    let s = openWindow(openWindow(emptyWm, "a", opts), "b", opts);
    s = minimizeWindow(s, "b");
    expect(topWindow(s)?.id).toBe("a");
    s = focusWindow(s, "b");
    expect(win(s, "b").minimized).toBe(false);
    expect(topWindow(s)?.id).toBe("b");
  });

  it("closes", () => {
    expect(closeWindow(openWindow(emptyWm, "a", opts), "a").windows).toEqual([]);
  });

  it("reopens saved snapped windows in their zone", () => {
    const saved = { rect: { x: 10, y: 10, w: 500, h: 400 }, zone: "left" as const };
    const s = openWindow(emptyWm, "a", { ...opts, saved });
    expect(win(s, "a").rect).toEqual(zoneRect("left", bounds));
    expect(geometryOf(win(s, "a"))).toEqual(saved);
  });
});

describe("snapping", () => {
  it("snaps, remembers the free rect, and restores it", () => {
    let s = openWindow(emptyWm, "a", opts);
    const free = win(s, "a").rect;
    s = snapWindow(s, "a", "right", bounds);
    expect(win(s, "a").rect).toEqual(zoneRect("right", bounds));
    s = snapWindow(s, "a", "top-right", bounds);
    expect(win(s, "a").restore).toEqual(free);
    s = unsnapWindow(s, "a", bounds);
    expect(win(s, "a")).toMatchObject({ zone: null, rect: free, restore: null });
  });

  it("toggles maximize", () => {
    let s = toggleMaximize(openWindow(emptyWm, "a", opts), "a", bounds);
    expect(win(s, "a").zone).toBe("maximize");
    s = toggleMaximize(s, "a", bounds);
    expect(win(s, "a").zone).toBeNull();
  });

  it("frees a snapped window that is moved by hand", () => {
    let s = snapWindow(openWindow(emptyWm, "a", opts), "a", "left", bounds);
    s = setRect(s, "a", { x: 100, y: 100, w: 500, h: 400 }, bounds);
    expect(win(s, "a")).toMatchObject({ zone: null, restore: null, rect: { x: 100, y: 100, w: 500, h: 400 } });
  });

  it("refills zones after a resize of the screen", () => {
    let s = snapWindow(openWindow(emptyWm, "a", opts), "a", "left", bounds);
    const small = { width: 800, height: 600 };
    s = relayout(s, small);
    expect(win(s, "a").rect).toEqual(zoneRect("left", small));
  });
});
