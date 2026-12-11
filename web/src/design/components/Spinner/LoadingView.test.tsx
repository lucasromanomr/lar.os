// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { LoadingView } from "./LoadingView";

describe("LoadingView", () => {
  it("announces its label as a status", () => {
    render(<LoadingView label="Loading" />);
    expect(screen.getByRole("status").textContent).toBe("Loading");
  });

  it("keeps the caller's class", () => {
    const { container } = render(<LoadingView label="Loading" className="extra" />);
    expect(container.firstElementChild?.classList.contains("extra")).toBe(true);
  });
});
