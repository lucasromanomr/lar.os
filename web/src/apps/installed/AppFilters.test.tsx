// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { AppFilters } from "./AppFilters";
import { initialFilter } from "./filterInstalled";

it("can clear search alone or reset both filters without dismissing the sidebar", () => {
  const onChange = vi.fn();
  const dismiss = vi.fn();
  const value = { state: "attention", query: "photos" } as const;
  render(
    <div role="presentation" onClick={dismiss}>
      <AppFilters count={0} total={4} value={value} onChange={onChange} />
    </div>,
  );
  const field = screen.getByRole("searchbox", { name: "Search apps…" });
  const picker = screen.getByRole("combobox", { name: "App status" });
  fireEvent.change(picker, { target: { value: "running" } });
  expect(onChange).toHaveBeenLastCalledWith({ query: "photos", state: "running" });
  fireEvent.keyDown(field, { key: "Escape" });
  expect(onChange).toHaveBeenLastCalledWith({ query: "", state: "attention" });
  expect(screen.getByRole("status").textContent).toBe("No matching apps");
  fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
  expect(onChange).toHaveBeenLastCalledWith(initialFilter);
  expect(document.activeElement).toBe(field);
  expect(dismiss).not.toHaveBeenCalled();
});

it("shows results for a filter but omits the controls for an empty server", () => {
  const onChange = vi.fn();
  const view = render(<AppFilters count={0} total={0} value={initialFilter} onChange={onChange} />);
  expect(screen.queryByRole("searchbox")).toBeNull();
  view.rerender(<AppFilters count={2} total={8} value={{ state: "running", query: "" }} onChange={onChange} />);
  expect(screen.getByRole("status").textContent).toBe("Showing 2 of 8");
  fireEvent.change(screen.getByRole("searchbox"), { target: { value: "Music" } });
  expect(onChange).toHaveBeenCalledWith({ query: "Music", state: "running" });
});
