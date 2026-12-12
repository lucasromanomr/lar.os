// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useSelection } from "./useSelection";

const selected = (paths: ReadonlySet<string>) => [...paths].sort();

describe("useSelection", () => {
  it("a plain click picks one item; Cmd or Ctrl click adds and removes", () => {
    const { result } = renderHook(() => useSelection("Docs"));
    act(() => result.current.click("Docs/a"));
    act(() => result.current.click("Docs/b"));
    expect(selected(result.current.paths)).toEqual(["Docs/b"]);
    act(() => result.current.click("Docs/c", { metaKey: true, ctrlKey: false }));
    act(() => result.current.click("Docs/a", { metaKey: false, ctrlKey: true }));
    expect(selected(result.current.paths)).toEqual(["Docs/a", "Docs/b", "Docs/c"]);
    act(() => result.current.click("Docs/b", { metaKey: true, ctrlKey: false }));
    expect(selected(result.current.paths)).toEqual(["Docs/a", "Docs/c"]);
  });

  it("toggles repeated taps until Done or a change of folder", () => {
    const { result, rerender } = renderHook(({ dir }) => useSelection(dir), { initialProps: { dir: "Docs" } });
    act(() => result.current.begin());
    act(() => result.current.click("Docs/a"));
    act(() => result.current.click("Docs/b"));
    expect(selected(result.current.paths)).toEqual(["Docs/a", "Docs/b"]);
    act(() => result.current.click("Docs/a"));
    expect(selected(result.current.paths)).toEqual(["Docs/b"]);
    act(() => result.current.done());
    expect(result.current.paths.size).toBe(0);
    expect(result.current.selecting).toBe(false);
    act(() => result.current.begin());
    rerender({ dir: "Photos" });
    rerender({ dir: "Docs" });
    expect(result.current.selecting).toBe(false);
  });

  it("right-click keeps a selection that holds the item and replaces one that does not", () => {
    const { result } = renderHook(() => useSelection("Docs"));
    act(() => result.current.click("Docs/a"));
    act(() => result.current.click("Docs/b", { metaKey: true, ctrlKey: false }));
    act(() => void result.current.ensure("Docs/a"));
    expect(selected(result.current.paths)).toEqual(["Docs/a", "Docs/b"]);
    act(() => void result.current.ensure("Docs/z"));
    expect(selected(result.current.paths)).toEqual(["Docs/z"]);
    act(() => result.current.clear());
    expect(result.current.paths.size).toBe(0);
  });

  it("a new folder starts with nothing selected", () => {
    const { result, rerender } = renderHook(({ dir }) => useSelection(dir), { initialProps: { dir: "Docs" } });
    act(() => result.current.click("Docs/a"));
    rerender({ dir: "Photos" });
    expect(result.current.paths.size).toBe(0);
    act(() => result.current.click("Photos/b", { metaKey: true, ctrlKey: false }));
    expect(selected(result.current.paths)).toEqual(["Photos/b"]);
  });

  it("selects a revealed item, and again when the same item is revealed anew", () => {
    const { result, rerender } = renderHook(({ dir, seq }) => useSelection(dir, seq ? { dir, path: `${dir}/x`, seq } : undefined), {
      initialProps: { dir: "Docs", seq: 0 },
    });
    expect(result.current.paths.size).toBe(0);
    rerender({ dir: "Media", seq: 1 });
    expect(selected(result.current.paths)).toEqual(["Media/x"]);
    act(() => result.current.click("Media/y"));
    rerender({ dir: "Media", seq: 1 });
    expect(selected(result.current.paths)).toEqual(["Media/y"]);
    rerender({ dir: "Media", seq: 2 });
    expect(selected(result.current.paths)).toEqual(["Media/x"]);
  });
});
