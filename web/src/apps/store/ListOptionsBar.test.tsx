// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { StoreSourceDto } from "@/api/apps";
import { DEFAULT_OPTIONS } from "./filters";
import { SourcesContext } from "./installed";
import { ListOptionsBar } from "./ListOptionsBar";

const source = (id: string, enabled = true) => ({ id, name: id.toUpperCase(), url: "", kind: "casaos", enabled, builtin: id === "casaos", appCount: 1 }) as StoreSourceDto;

function withSources(ids: StoreSourceDto[], onChange = vi.fn()) {
  render(
    <SourcesContext.Provider value={new Map(ids.map((s) => [s.id, s]))}>
      <ListOptionsBar options={DEFAULT_OPTIONS} onChange={onChange} />
    </SourcesContext.Provider>,
  );
  return onChange;
}

describe("ListOptionsBar", () => {
  it("changes the order and the processor filter", () => {
    const onChange = vi.fn();
    render(<ListOptionsBar options={DEFAULT_OPTIONS} onChange={onChange} />);
    fireEvent.click(screen.getByRole("radio", { name: "Recent" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_OPTIONS, sort: "updated" });
    fireEvent.click(screen.getByRole("switch", { name: "Other processors" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_OPTIONS, allArchitectures: true });
  });

  it("filters by one of the enabled stores", () => {
    const onChange = withSources([source("casaos"), source("bear"), source("off", false)]);
    const select = screen.getByRole("combobox", { name: "Store" });
    expect(screen.queryByRole("option", { name: "OFF" })).toBeNull();
    fireEvent.change(select, { target: { value: "bear" } });
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_OPTIONS, source: "bear" });
  });

  it("keeps the store filter in sight with a single store", () => {
    withSources([source("casaos")]);
    expect(screen.getByRole("combobox", { name: "Store" })).toBeTruthy();
  });

  it("shows the Filters button and hides the processor filter when asked", () => {
    render(<ListOptionsBar options={DEFAULT_OPTIONS} onChange={vi.fn()} hideArch />);
    expect(screen.queryByRole("switch")).toBeNull();
    expect(screen.getByRole("button", { name: "Filters" })).toBeTruthy();
  });

  it("counts the filters that are on", () => {
    render(<ListOptionsBar options={{ ...DEFAULT_OPTIONS, origin: "thirdParty", noSystemAccess: true }} onChange={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Filters (2)" })).toBeTruthy();
  });
});
