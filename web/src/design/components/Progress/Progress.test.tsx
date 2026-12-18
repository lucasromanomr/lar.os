// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ProgressBar } from "./ProgressBar";
import { Ring } from "./Ring";

describe("progress", () => {
  it("exposes a clamped, rounded value", () => {
    render(<ProgressBar label="Disk" percent={140} />);
    expect(screen.getByRole("progressbar", { name: "Disk" }).getAttribute("aria-valuenow")).toBe("100");
  });

  it("distinguishes a missing measurement from a measured zero", () => {
    const view = render(<ProgressBar kind="accent" label="Download" percent={null} />);
    expect(screen.getByRole("progressbar").hasAttribute("aria-valuenow")).toBe(false);
    view.rerender(<ProgressBar kind="accent" label="Download" percent={0} />);
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("0");
  });

  it("draws the ring with its label in the middle", () => {
    render(<Ring label="CPU" percent={42.4}>42%</Ring>);
    const ring = screen.getByRole("progressbar", { name: "CPU" });
    expect(ring.getAttribute("aria-valuenow")).toBe("42");
    expect(ring.textContent).toBe("42%");
  });
});
