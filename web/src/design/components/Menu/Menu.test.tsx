// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Menu } from "./Menu";

function open(items: Parameters<typeof Menu>[0]["items"]) {
  render(<Menu trigger={<button type="button">More</button>} items={items} />);
  fireEvent.keyDown(screen.getByRole("button", { name: "More" }), { key: "Enter" });
}

describe("Menu", () => {
  it("announces checkable items and closes after a plain choice", () => {
    const onSelect = vi.fn();
    open([{ label: "Grid", checked: true, onSelect }]);
    const item = screen.getByRole("menuitemcheckbox", { name: "Grid" });
    expect(item.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(item);
    expect(onSelect).toHaveBeenCalledOnce();
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("stays open after a keepOpen item", () => {
    const onSelect = vi.fn();
    open([{ label: "CPU", checked: false, keepOpen: true, onSelect }]);
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "CPU" }));
    expect(onSelect).toHaveBeenCalledOnce();
    expect(screen.getByRole("menu")).toBeTruthy();
  });
});
