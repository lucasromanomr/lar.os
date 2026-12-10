import { describe, expect, it } from "vitest";
import type { FileEntry } from "@/api/files";
import { getClip, pastePlan, setClip } from "./clipboard";

const entry = (path: string, kind: FileEntry["kind"] = "file"): FileEntry => ({
  name: path.slice(path.lastIndexOf("/") + 1),
  path,
  kind,
  sizeBytes: 0,
  modified: "2026-12-10T00:00:00Z",
});

describe("pastePlan", () => {
  it("copies everything, even into the same folder (a duplicate)", () => {
    const clip = { mode: "copy" as const, entries: [entry("A/x.txt"), entry("A/B", "dir")] };
    expect(pastePlan(clip, "A")).toEqual([
      { op: "copy", from: "A/x.txt" },
      { op: "copy", from: "A/B" },
    ]);
  });

  it("moves cut items, leaving those already there", () => {
    const clip = { mode: "cut" as const, entries: [entry("A/x.txt"), entry("C/y.txt")] };
    expect(pastePlan(clip, "A")).toEqual([{ op: "move", from: "C/y.txt" }]);
  });

  it("never pastes a folder into itself", () => {
    const clip = { mode: "copy" as const, entries: [entry("A/B", "dir")] };
    expect(pastePlan(clip, "A/B")).toEqual([]);
    expect(pastePlan(clip, "A/B/C")).toEqual([]);
    expect(pastePlan(clip, "A/Bc")).toHaveLength(1);
  });
});

describe("clipboard store", () => {
  it("keeps the last clip", () => {
    setClip({ mode: "cut", entries: [entry("a")] });
    expect(getClip()?.mode).toBe("cut");
    setClip(null);
    expect(getClip()).toBeNull();
  });
});
