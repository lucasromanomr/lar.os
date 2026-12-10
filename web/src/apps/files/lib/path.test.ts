import { describe, expect, it } from "vitest";
import { baseName, crumbs, extension, joinPath, nameProblem, parentPath, stemLength } from "./path";

describe("path helpers", () => {
  it("joins and splits relative paths", () => {
    expect(joinPath("", "a")).toBe("a");
    expect(joinPath("a/b", "c")).toBe("a/b/c");
    expect(parentPath("a/b/c")).toBe("a/b");
    expect(parentPath("a")).toBe("");
    expect(parentPath("")).toBe("");
    expect(baseName("a/b/c.txt")).toBe("c.txt");
  });

  it("builds crumbs from the root", () => {
    expect(crumbs("")).toEqual([{ name: "", path: "" }]);
    expect(crumbs("Media/Photos")).toEqual([
      { name: "", path: "" },
      { name: "Media", path: "Media" },
      { name: "Photos", path: "Media/Photos" },
    ]);
  });

  it("reads extensions", () => {
    expect(extension("photo.JPG")).toBe("jpg");
    expect(extension(".env")).toBe("");
    expect(extension("Makefile")).toBe("");
    expect(stemLength("archive.tar.gz")).toBe(11);
    expect(stemLength("README")).toBe(6);
  });

  it("validates names like the server", () => {
    expect(nameProblem("ok.txt")).toBeNull();
    expect(nameProblem("  ")).toBe("empty");
    expect(nameProblem("a/b")).toBe("slash");
    expect(nameProblem("..")).toBe("dots");
    expect(nameProblem("é".repeat(128))).toBe("long");
    expect(nameProblem("a".repeat(255))).toBeNull();
  });
});
