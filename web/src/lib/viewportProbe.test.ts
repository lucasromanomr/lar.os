// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { showViewportProbe, viewportProbeEnabled, viewportReport } from "./viewportProbe";

function memoryStorage() {
  const map = new Map<string, string>();
  return {
    getItem: (k: string) => map.get(k) ?? null,
    setItem: (k: string, v: string) => void map.set(k, v),
    removeItem: (k: string) => void map.delete(k),
  };
}

describe("viewportProbeEnabled", () => {
  it("is off by default", () => {
    expect(viewportProbeEnabled("", memoryStorage())).toBe(false);
  });

  it("turns on from the address and stays on", () => {
    const storage = memoryStorage();
    expect(viewportProbeEnabled("?debug=viewport", storage)).toBe(true);
    expect(viewportProbeEnabled("", storage)).toBe(true);
  });

  it("turns off with debug=off", () => {
    const storage = memoryStorage();
    viewportProbeEnabled("?debug=viewport", storage);
    expect(viewportProbeEnabled("?debug=off", storage)).toBe(false);
    expect(viewportProbeEnabled("", storage)).toBe(false);
  });
});

describe("showViewportProbe", () => {
  afterEach(() => {
    document.body.innerHTML = "";
  });

  it("reports the window sizes and removes itself", () => {
    const lines = viewportReport(window);
    expect(lines.some((l) => l.startsWith(`inner ${window.innerWidth}×${window.innerHeight}`))).toBe(true);
    expect(lines.some((l) => l.startsWith("100lvh "))).toBe(true);
    const stop = showViewportProbe(window);
    expect(document.body.querySelector("pre")?.textContent).toContain("start");
    stop();
    expect(document.body.querySelector("pre")).toBeNull();
  });
});
