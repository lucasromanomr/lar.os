// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_OPTIONS } from "./filters";
import { ListOptionsBar } from "./ListOptionsBar";

describe("ListOptionsBar", () => {
  it("changes the order and the processor filter", () => {
    const onChange = vi.fn();
    render(<ListOptionsBar options={DEFAULT_OPTIONS} onChange={onChange} />);
    fireEvent.click(screen.getByRole("radio", { name: "Recent" }));
    expect(onChange).toHaveBeenLastCalledWith({ sort: "updated", allArchitectures: false });
    fireEvent.click(screen.getByRole("switch", { name: "Other processors" }));
    expect(onChange).toHaveBeenLastCalledWith({ sort: "name", allArchitectures: true });
  });

  it("hides the processor filter when asked", () => {
    render(<ListOptionsBar options={DEFAULT_OPTIONS} onChange={vi.fn()} hideArch />);
    expect(screen.queryByRole("switch")).toBeNull();
  });
});
