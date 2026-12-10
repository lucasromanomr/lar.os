// @vitest-environment happy-dom
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Download, Folder } from "./catalog";

describe("icon catalog", () => {
  it("draws a decorative svg with its motion", () => {
    const { container } = render(<Download className="x" />);
    const svg = container.querySelector("svg");
    expect(svg?.getAttribute("aria-hidden")).toBe("true");
    expect(svg?.getAttribute("data-motion")).toBe("down");
    expect(svg?.getAttribute("class")).toContain("x");
  });

  it("is announced when labelled and passes size and stroke", () => {
    const { container } = render(<Folder aria-label="Folder" size={16} strokeWidth={2} />);
    const svg = container.querySelector("svg");
    expect(svg?.getAttribute("aria-hidden")).toBeNull();
    expect(svg?.getAttribute("width")).toBe("16");
    expect(svg?.hasAttribute("data-motion")).toBe(false);
  });
});
