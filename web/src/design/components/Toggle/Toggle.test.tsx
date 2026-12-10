// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Toggle } from "./Toggle";

describe("Toggle", () => {
  it("is a switch that reports the next state", () => {
    const onChange = vi.fn();
    render(<Toggle label="24-hour clock" checked={false} onChange={onChange} />);
    const toggle = screen.getByRole("switch", { name: "24-hour clock" });
    expect(toggle.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(toggle);
    expect(onChange).toHaveBeenCalledWith(true);
  });
});
