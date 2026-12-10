import { describe, expect, it } from "vitest";
import { parentColumns } from "./columns";

describe("parentColumns", () => {
  it("has none at the root", () => {
    expect(parentColumns("")).toEqual([]);
  });

  it("lists every folder above, each with the child leading down", () => {
    expect(parentColumns("A/B")).toEqual([
      { dir: "", child: "A" },
      { dir: "A", child: "A/B" },
    ]);
  });

  it("keeps only the nearest ones when the folder is deep", () => {
    expect(parentColumns("a/b/c/d", 2)).toEqual([
      { dir: "a/b", child: "a/b/c" },
      { dir: "a/b/c", child: "a/b/c/d" },
    ]);
  });
});
