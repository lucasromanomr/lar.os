import { afterEach, describe, expect, it } from "vitest";
import type { FileEntry } from "@/api/files";
import { setSpaceNames } from "@/api/spaces";
import { selectedPaths, selectionSummary } from "./selection";

function entry(path: string, sizeBytes = 0, kind: FileEntry["kind"] = "file"): FileEntry {
  return { path, name: path.split("/").at(-1) ?? "", kind, sizeBytes, modified: "" };
}

describe("selectionSummary", () => {
  it("uses the list units for zero, single and multiple file sizes", () => {
    expect(selectionSummary([entry("zero")], 4, false)).toBe("1 of 4 selected · 0 B");
    expect(selectionSummary([entry("a", 512)], 4, true)).toBe("1/4 · 512 B");
    expect(selectionSummary([entry("a", 512), entry("b", 1024)], 6, false)).toBe("2 of 6 selected · 1.5 KB");
  });

  it("omits sizes rather than reporting a partial total", () => {
    expect(selectionSummary([], 3, true)).toBe("0/3");
    for (const other of [entry("b", 0, "dir"), entry("c", 2, "symlink"), entry("d", -1), entry("e", NaN), entry("f", Number.MAX_SAFE_INTEGER)]) {
      expect(selectionSummary([entry("a", 1024), other], 3, true)).toBe("2/3");
    }
  });
});

describe("selectedPaths", () => {
  afterEach(() => setSpaceNames([]));

  it("uses visible folder names for shares, preserving selection order and spaces", () => {
    setSpaceNames([{ id: 12, name: "Family photos", writable: false }]);
    expect(selectedPaths([entry("::12/Trip/a b.jpg"), entry("Music", 0, "dir")])).toBe("Family photos/Trip/a b.jpg\nMusic");
  });

  it("rejects the whole group for unknown shares, absolute paths, URLs and ambiguous lines", () => {
    expect(selectedPaths([])).toBeNull();
    for (const path of ["::42/file", "/host/files", "../other", "https://user:pass@example.org/x", "a\nb", "a\rb", "a\u2028b"]) {
      expect(selectedPaths([entry("safe"), entry(path)])).toBeNull();
    }
    setSpaceNames([{ id: 7, name: "unknown/share" }]);
    expect(selectedPaths([entry("::7/file")])).toBeNull();
  });
});
