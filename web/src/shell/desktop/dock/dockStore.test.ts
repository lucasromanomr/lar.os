import { describe, expect, it } from "vitest";
import { DOCK_MAX, keep, keepAt, keptApps, moveKept, unkeep } from "./dockStore";
import { dropIndex } from "./dockDrop";

describe("dock model", () => {
  it("defaults to the pinned apps and drops apps that are gone", () => {
    expect(keptApps(null, ["a", "b", "c"], ["a", "b"])).toEqual(["a", "b"]);
    expect(keptApps(["c", "x", "a"], ["a", "b", "c"], ["a", "b"])).toEqual(["c", "a"]);
    expect(keptApps([], ["a"], ["a"])).toEqual([]);
  });
  it("keeps, removes and moves", () => {
    expect(keep(["a"], "b")).toEqual(["a", "b"]);
    expect(keep(["a"], "a")).toEqual(["a"]);
    expect(keep(Array.from({ length: DOCK_MAX }, (_, i) => `${i}`), "x")).toHaveLength(DOCK_MAX);
    expect(unkeep(["a", "b"], "a")).toEqual(["b"]);
    expect(moveKept(["a", "b", "c"], 0, 2)).toEqual(["b", "c", "a"]);
  });
});

describe("dropping into the Dock", () => {
  it("keeps installed apps before they load", () => {
    expect(keptApps(["files", "installed:jellyfin", "gone"], ["files"], [])).toEqual(["files", "installed:jellyfin"]);
  });

  it("inserts at the drop place, moving an app already kept", () => {
    expect(keepAt(["a", "b", "c"], "x", 1)).toEqual(["a", "x", "b", "c"]);
    expect(keepAt(["a", "b", "c"], "c", 0)).toEqual(["c", "a", "b"]);
    expect(keepAt(["a"], "x", 99)).toEqual(["a", "x"]);
  });

  it("leaves a full Dock alone", () => {
    const full = Array.from({ length: DOCK_MAX }, (_, i) => `app${i}`);
    expect(keepAt(full, "x", 0)).toEqual(full);
  });

  it("finds the slot by icon centres", () => {
    expect(dropIndex([10, 60, 110], 0)).toBe(0);
    expect(dropIndex([10, 60, 110], 70)).toBe(2);
    expect(dropIndex([10, 60, 110], 200)).toBe(3);
    expect(dropIndex([], 5)).toBe(0);
  });
});
