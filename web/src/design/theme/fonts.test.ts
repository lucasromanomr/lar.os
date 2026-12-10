// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { applyFont, parseFont } from "./fonts";

describe("font choice", () => {
  it("reads a stored value, anything unknown is Nunito", () => {
    expect(parseFont("inter")).toBe("inter");
    expect(parseFont("system")).toBe("system");
    expect(parseFont("comic-sans")).toBe("nunito");
    expect(parseFont(null)).toBe("nunito");
  });

  it("marks <html> only for the non-default fonts", () => {
    const root = document.createElement("html");
    applyFont(root, "inter");
    expect(root.dataset.font).toBe("inter");
    applyFont(root, "nunito");
    expect(root.dataset.font).toBeUndefined();
  });
});
