import { describe, expect, it } from "vitest";
import type { FileEntry } from "../../api/contracts";
import {
  canGoBack,
  canGoForward,
  crumbs,
  current,
  fileKind,
  goBack,
  goForward,
  historyStart,
  matches,
  navigate,
  parentPath,
  rangeOf,
  sortEntries,
  uniqueName,
} from "./model";

const entry = (name: string, kind: FileEntry["kind"], sizeBytes = 0, modified = "2026-01-01T00:00:00Z"): FileEntry => ({
  name,
  path: name,
  kind,
  sizeBytes,
  modified,
});

describe("history", () => {
  it("goes back and forward, and a new place drops the forward stack", () => {
    let h = historyStart({ kind: "dir", path: "" });
    h = navigate(h, { kind: "dir", path: "a" });
    h = navigate(h, { kind: "dir", path: "a/b" });
    h = goBack(h);
    expect(current(h)).toEqual({ kind: "dir", path: "a" });
    expect(canGoForward(h)).toBe(true);
    h = navigate(h, { kind: "trash" });
    expect(canGoForward(h)).toBe(false);
    expect(h.stack).toHaveLength(3);
    h = goForward(goBack(goBack(h)));
    expect(current(h)).toEqual({ kind: "dir", path: "a" });
  });

  it("ignores navigating to the current place and stops at the ends", () => {
    const h = historyStart({ kind: "dir", path: "x" });
    expect(navigate(h, { kind: "dir", path: "x" })).toBe(h);
    expect(canGoBack(h)).toBe(false);
    expect(goBack(h)).toBe(h);
  });
});

describe("paths", () => {
  it("finds parents and crumbs", () => {
    expect(parentPath("")).toBeNull();
    expect(parentPath("a")).toBe("");
    expect(parentPath("a/b/c")).toBe("a/b");
    expect(crumbs("")).toEqual([""]);
    expect(crumbs("a/b")).toEqual(["", "a", "a/b"]);
  });
});

describe("fileKind", () => {
  it("reads the extension, case-insensitively", () => {
    expect(fileKind(entry("x", "dir"))).toBe("folder");
    expect(fileKind(entry("IMG_1.HEIC", "file"))).toBe("image");
    expect(fileKind(entry("a.tar.zst", "file"))).toBe("archive");
    expect(fileKind(entry("ubuntu.iso", "file"))).toBe("disk");
    expect(fileKind(entry(".bashrc", "file"))).toBe("file");
    expect(fileKind(entry("noext", "file"))).toBe("file");
  });
});

describe("sortEntries", () => {
  const list = [
    entry("b.txt", "file", 10, "2026-01-03T00:00:00Z"),
    entry("Zeta", "dir", 0, "2026-01-01T00:00:00Z"),
    entry("a10.txt", "file", 30, "2026-01-02T00:00:00Z"),
    entry("a2.txt", "file", 20, "2026-01-04T00:00:00Z"),
    entry("alpha", "dir", 0, "2026-01-05T00:00:00Z"),
  ];

  it("keeps folders first and sorts names naturally", () => {
    expect(sortEntries(list, { key: "name", descending: false }).map((e) => e.name)).toEqual([
      "alpha",
      "Zeta",
      "a2.txt",
      "a10.txt",
      "b.txt",
    ]);
  });

  it("sorts by size and date, both directions", () => {
    expect(sortEntries(list, { key: "size", descending: true }).map((e) => e.name).slice(2)).toEqual([
      "a10.txt",
      "a2.txt",
      "b.txt",
    ]);
    expect(sortEntries(list, { key: "modified", descending: false }).map((e) => e.name).slice(2)).toEqual([
      "a10.txt",
      "b.txt",
      "a2.txt",
    ]);
  });
});

describe("matches", () => {
  it("ignores case and accents", () => {
    expect(matches("Músicas", "music")).toBe(true);
    expect(matches("Orçamento.xlsx", "ORCA")).toBe(true);
    expect(matches("foto.jpg", "  ")).toBe(true);
    expect(matches("foto.jpg", "video")).toBe(false);
  });
});

describe("uniqueName", () => {
  it("adds a number when the name is taken", () => {
    expect(uniqueName("untitled folder", new Set())).toBe("untitled folder");
    expect(uniqueName("untitled folder", new Set(["untitled folder", "untitled folder 2"]))).toBe("untitled folder 3");
  });
});

describe("rangeOf", () => {
  it("works in both directions", () => {
    expect(rangeOf([1, 2, 3, 4, 5], 3, 1)).toEqual([2, 3, 4]);
    expect(rangeOf([1, 2, 3], 0, 0)).toEqual([1]);
  });
});
