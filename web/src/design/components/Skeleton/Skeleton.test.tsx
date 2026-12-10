// @vitest-environment happy-dom
import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Skeleton } from "./Skeleton";

describe("Skeleton", () => {
  it("is hidden from screen readers and takes its size", () => {
    const { container } = render(<Skeleton width="45%" height={14} />);
    const bar = container.firstElementChild as HTMLElement;
    expect(bar.getAttribute("aria-hidden")).toBe("true");
    expect(bar.style.width).toBe("45%");
    expect(bar.style.height).toBe("14px");
  });

  it("gives blocks continuous corners", () => {
    const { container } = render(<Skeleton shape="block" />);
    expect(container.firstElementChild?.classList.contains("sq")).toBe(true);
  });
});
