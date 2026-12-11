// @vitest-environment happy-dom
import { act, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { Download, Folder } from "./catalog";
import { setIconPackData } from "./packStore";

afterEach(() => setIconPackData(null));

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

  it("switches to the chosen pack and falls back to Hugeicons for a missing name", () => {
    const { container } = render(
      <>
        <Folder size={20} />
        <Download />
      </>,
    );
    act(() => setIconPackData({ size: 256, stroke: false, icons: { Folder: '<path id="pack"/>' } }));
    const [folder, download] = container.querySelectorAll("svg");
    expect(folder?.getAttribute("viewBox")).toBe("0 0 256 256");
    expect(folder?.getAttribute("width")).toBe("20");
    expect(folder?.querySelector("#pack")).not.toBeNull();
    expect(folder?.getAttribute("aria-hidden")).toBe("true");
    expect(download?.querySelector("#pack")).toBeNull();
    act(() => setIconPackData(null));
    expect(container.querySelector("#pack")).toBeNull();
  });

  it("scales a line pack's stroke to its grid", () => {
    setIconPackData({ size: 48, stroke: true, icons: { Folder: "<path/>" } });
    const { container } = render(<Folder strokeWidth={1.5} />);
    expect(container.querySelector("svg")?.getAttribute("stroke-width")).toBe("3");
  });
});
