// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DEFAULT_OPTIONS } from "./filters";
import { FiltersMenu } from "./FiltersMenu";

function open(props: Partial<Parameters<typeof FiltersMenu>[0]> = {}) {
  const onChange = vi.fn();
  render(<FiltersMenu options={DEFAULT_OPTIONS} onChange={onChange} {...props} />);
  const trigger = screen.getByRole("button", { name: /Filters/ });
  fireEvent.pointerDown(trigger, { button: 0, ctrlKey: false, pointerType: "mouse" });
  return onChange;
}

describe("FiltersMenu", () => {
  it("picks the kind of store and system access", () => {
    const onChange = open();
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "Added stores only" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_OPTIONS, origin: "thirdParty" });
    fireEvent.click(screen.getByRole("menuitemcheckbox", { name: "Hide apps that ask for system access" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_OPTIONS, noSystemAccess: true });
  });

  it("has no installed filter on lists of installed apps", () => {
    open({ installedList: true });
    expect(screen.queryByRole("menuitemcheckbox", { name: "Hide installed apps" })).toBeNull();
  });

  it("clears the filters and leads to the Sources page", () => {
    const onManageSources = vi.fn();
    const onChange = open({ options: { ...DEFAULT_OPTIONS, hideInstalled: true, sort: "updated" }, onManageSources });
    fireEvent.click(screen.getByRole("menuitem", { name: "Clear filters" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_OPTIONS, sort: "updated" });
  });

  it("opens the Sources page", () => {
    const onManageSources = vi.fn();
    open({ onManageSources });
    fireEvent.click(screen.getByRole("menuitem", { name: "Manage stores…" }));
    expect(onManageSources).toHaveBeenCalled();
  });
});
