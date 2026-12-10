// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Folder } from "../../hooks/useFolder";
import { DEFAULT_FILTERS } from "../../lib/search";
import { SearchBar } from "./SearchBar";

function folder(change: Partial<Folder> = {}): Folder {
  const deep = { active: true, entries: [], loading: false, failed: false, truncated: false, reload: vi.fn() };
  return { filters: DEFAULT_FILTERS, setFilters: vi.fn(), deep, ...change } as unknown as Folder;
}

describe("SearchBar", () => {
  it("switches the scope and hides the filters for this folder only", () => {
    const open = folder();
    const { rerender } = render(<SearchBar folder={open} />);
    expect(screen.getByLabelText("Kind")).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "This Folder" }));
    expect(open.setFilters).toHaveBeenCalledWith({ ...DEFAULT_FILTERS, scope: "folder" });
    rerender(<SearchBar folder={folder({ filters: { ...DEFAULT_FILTERS, scope: "folder" } })} />);
    expect(screen.queryByLabelText("Kind")).toBeNull();
  });

  it("says when the server cut the results", () => {
    const cut = folder();
    cut.deep.truncated = true;
    render(<SearchBar folder={cut} />);
    expect(screen.getByText("Showing the first results. Type more to narrow the search.")).toBeTruthy();
  });
});
