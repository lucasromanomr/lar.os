// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { fullscreenMaximize, setFullscreenMaximize } from "./fullscreenMaximize";

describe("full screen when maximized", () => {
  it("is off by default and remembered on this device", () => {
    expect(fullscreenMaximize()).toBe(false);
    setFullscreenMaximize(true);
    expect(fullscreenMaximize()).toBe(true);
    expect(localStorage.getItem("lar.fullscreenMaximize")).toBe("on");
    setFullscreenMaximize(false);
    expect(localStorage.getItem("lar.fullscreenMaximize")).toBeNull();
  });
});
