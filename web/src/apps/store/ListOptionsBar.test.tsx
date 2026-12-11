// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { StoreSourceDto } from "@/api/apps";
import { DEFAULT_OPTIONS } from "./filters";
import { SourcesContext } from "./installed";
import { ListOptionsBar } from "./ListOptionsBar";

describe("ListOptionsBar", () => {
  it("changes the order and the processor filter", () => {
    const onChange = vi.fn();
    render(<ListOptionsBar options={DEFAULT_OPTIONS} onChange={onChange} />);
    fireEvent.click(screen.getByRole("radio", { name: "Recent" }));
    expect(onChange).toHaveBeenLastCalledWith({ sort: "updated", allArchitectures: false, source: "" });
    fireEvent.click(screen.getByRole("switch", { name: "Other processors" }));
    expect(onChange).toHaveBeenLastCalledWith({ sort: "name", allArchitectures: true, source: "" });
  });

  it("offers a source filter only when more than one store is on", () => {
    const source = (id: string, enabled = true) => ({ id, name: id.toUpperCase(), url: "", kind: "casaos", enabled, builtin: id === "casaos", appCount: 1 }) as StoreSourceDto;
    const onChange = vi.fn();
    const sources = new Map([["casaos", source("casaos")], ["bear", source("bear")], ["off", source("off", false)]]);
    render(
      <SourcesContext.Provider value={sources}>
        <ListOptionsBar options={DEFAULT_OPTIONS} onChange={onChange} />
      </SourcesContext.Provider>,
    );
    const select = screen.getByRole("combobox", { name: "Store" });
    expect(screen.queryByRole("option", { name: "OFF" })).toBeNull();
    fireEvent.change(select, { target: { value: "bear" } });
    expect(onChange).toHaveBeenLastCalledWith({ ...DEFAULT_OPTIONS, source: "bear" });
  });

  it("has no source filter with a single store", () => {
    render(<ListOptionsBar options={DEFAULT_OPTIONS} onChange={vi.fn()} />);
    expect(screen.queryByRole("combobox")).toBeNull();
  });

  it("hides the processor filter when asked", () => {
    render(<ListOptionsBar options={DEFAULT_OPTIONS} onChange={vi.fn()} hideArch />);
    expect(screen.queryByRole("switch")).toBeNull();
  });
});
