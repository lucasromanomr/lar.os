// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { applyDensity, parseDensity } from "./density";
import { setFont } from "./fonts";

describe("density", () => {
  afterEach(() => localStorage.clear());

  it("reads a stored value, anything unknown is the default", () => {
    expect(parseDensity("compact")).toBe("compact");
    expect(parseDensity("huge")).toBe("default");
  });

  it("marks <html> only for non-default densities", () => {
    const root = document.createElement("html");
    applyDensity(root, "large");
    expect(root.dataset.density).toBe("large");
    applyDensity(root, "default");
    expect(root.dataset.density).toBeUndefined();
  });

  it("keeps device choices apart", () => {
    setFont("inter");
    expect(localStorage.getItem("lar.font")).toBe("inter");
    expect(localStorage.getItem("lar.density")).toBeNull();
    expect(document.documentElement.dataset.font).toBe("inter");
    setFont("nunito");
    expect(localStorage.getItem("lar.font")).toBeNull();
  });
});
