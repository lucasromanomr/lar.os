import { describe, expect, it } from "vitest";
import { DOCK_MAX, keep, keptApps, moveKept, unkeep } from "./dockStore";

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
