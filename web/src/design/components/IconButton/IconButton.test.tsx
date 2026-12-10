// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { IconButton } from "./IconButton";

describe("IconButton", () => {
  it("is named by its label and reports the pressed state", () => {
    render(<IconButton label="Sidebar" pressed>×</IconButton>);
    const button = screen.getByRole("button", { name: "Sidebar" });
    expect(button.getAttribute("aria-pressed")).toBe("true");
    expect(button.getAttribute("title")).toBe("Sidebar");
  });
});
