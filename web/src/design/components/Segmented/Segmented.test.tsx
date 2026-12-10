// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Segmented } from "./Segmented";

const options = [{ value: "a", label: "First" }, { value: "b", label: "Second" }] as const;

describe("Segmented", () => {
  it("marks the current option and selects another", () => {
    const onChange = vi.fn();
    render(<Segmented label="View" options={options} value="a" onChange={onChange} />);
    expect(screen.getByRole("radio", { name: "First" }).getAttribute("aria-checked")).toBe("true");
    expect(screen.getByRole("radio", { name: "Second" }).getAttribute("aria-checked")).toBe("false");
    fireEvent.click(screen.getByRole("radio", { name: "Second" }));
    expect(onChange).toHaveBeenCalledWith("b");
  });

  it("keeps one Tab stop and moves the selection with the arrow keys", () => {
    const onChange = vi.fn();
    render(<Segmented label="View" options={options} value="a" onChange={onChange} />);
    const first = screen.getByRole("radio", { name: "First" });
    expect(first.tabIndex).toBe(0);
    expect(screen.getByRole("radio", { name: "Second" }).tabIndex).toBe(-1);
    fireEvent.keyDown(first, { key: "ArrowRight" });
    expect(onChange).toHaveBeenCalledWith("b");
    fireEvent.keyDown(first, { key: "ArrowLeft" });
    expect(onChange).toHaveBeenLastCalledWith("b");
  });
});
