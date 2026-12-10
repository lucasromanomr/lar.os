// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { animationsEnabled, applyMotion, setAnimationsEnabled } from "./motion";

describe("motion preference", () => {
  afterEach(() => setAnimationsEnabled(true));

  it("marks the page and remembers the choice", () => {
    setAnimationsEnabled(false);
    expect(document.documentElement.dataset.motion).toBe("off");
    expect(localStorage.getItem("lar.motion")).toBe("off");
    expect(animationsEnabled()).toBe(false);
    setAnimationsEnabled(true);
    expect(document.documentElement.dataset.motion).toBeUndefined();
    expect(localStorage.getItem("lar.motion")).toBeNull();
  });

  it("only touches the attribute it owns", () => {
    const root = document.createElement("div");
    root.dataset.theme = "dark";
    applyMotion(root, false);
    expect({ ...root.dataset }).toEqual({ theme: "dark", motion: "off" });
  });
});
