// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { emptyWm, openWindow } from "../wm/windows";
import { loadGeometry, saveGeometry } from "./persistence";

afterEach(() => {
  localStorage.clear();
  vi.restoreAllMocks();
});

describe("window geometry persistence", () => {
  it("starts empty and ignores corrupt or non-object storage", () => {
    expect(loadGeometry()).toEqual({});
    localStorage.setItem("lar.windows.v2", "{not json");
    expect(loadGeometry()).toEqual({});
    localStorage.setItem("lar.windows.v2", "42");
    expect(loadGeometry()).toEqual({});
  });

  it("merges the open windows into what was saved before", () => {
    const terminal = { rect: { x: 1, y: 2, w: 300, h: 200 }, zone: null };
    localStorage.setItem("lar.windows.v2", JSON.stringify({ terminal }));
    const rect = { x: 40, y: 50, w: 640, h: 480 };
    const state = openWindow(emptyWm, "files", {
      bounds: { width: 1440, height: 900 },
      preferred: { w: 800, h: 600 },
      saved: { rect, zone: null },
    });
    saveGeometry(state);
    expect(loadGeometry()).toEqual({ terminal, files: { rect, zone: null } });
  });

  it("does not throw when storage is full", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    expect(() => saveGeometry(emptyWm)).not.toThrow();
  });
});
