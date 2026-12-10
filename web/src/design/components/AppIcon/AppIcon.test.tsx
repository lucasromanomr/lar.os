// @vitest-environment happy-dom
import { fireEvent, render } from "@testing-library/react";
import { Box } from "../../icons";
import { describe, expect, it } from "vitest";
import { AppIcon } from "./AppIcon";

describe("AppIcon", () => {
  it("shows the glyph when there is no image", () => {
    const { container } = render(<AppIcon icon={Box} tone="blue" />);
    expect(container.querySelector("svg")).not.toBeNull();
    expect(container.querySelector("[data-tone=blue]")).not.toBeNull();
  });

  it("falls back to the glyph when the image fails to load", () => {
    const { container } = render(<AppIcon icon={Box} tone="green" src="/logo.png" />);
    const img = container.querySelector("img");
    expect(img).not.toBeNull();
    if (img) fireEvent.error(img);
    expect(container.querySelector("img")).toBeNull();
    expect(container.querySelector("[data-tone=green]")).not.toBeNull();
  });

  it("tries again when the image address changes", () => {
    const { container, rerender } = render(<AppIcon icon={Box} tone="green" src="/a.png" />);
    const img = container.querySelector("img");
    if (img) fireEvent.error(img);
    rerender(<AppIcon icon={Box} tone="green" src="/b.png" />);
    expect(container.querySelector("img")?.getAttribute("src")).toBe("/b.png");
    rerender(<AppIcon icon={Box} tone="green" src={null} />);
    rerender(<AppIcon icon={Box} tone="green" src="/a.png" />);
    expect(container.querySelector("img")?.getAttribute("src")).toBe("/a.png");
  });

  it("takes a CSS length and wraps the tile for a shadow", () => {
    const { container } = render(<AppIcon icon={Box} tone="blue" size="clamp(48px, 8vw, 64px)" shadow />);
    const wrapper = container.firstElementChild as HTMLElement;
    expect(wrapper.style.getPropertyValue("--size")).toBe("clamp(48px, 8vw, 64px)");
    expect(wrapper.querySelector("[data-tone=blue]")).not.toBeNull();
  });
});
