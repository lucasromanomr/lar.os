import { describe, expect, it } from "vitest";
import { carriesFiles, droppedItems, pickedFolder, readFolder, type FsEntry } from "./dropped";

const fileEntry = (name: string): FsEntry => ({ isDirectory: false, name, file: (ok) => ok(new File(["x"], name)) });
const dirEntry = (name: string, children: FsEntry[]): FsEntry => ({
  isDirectory: true,
  name,
  createReader: () => {
    // Two batches, then the empty answer that ends the read, as browsers do.
    const batches = [children.slice(0, 1), children.slice(1), []];
    return { readEntries: (ok) => ok(batches.shift() ?? []) };
  },
});

describe("dropped files", () => {
  it("detects file drags", () => {
    expect(carriesFiles(["Files"])).toBe(true);
    expect(carriesFiles(["text/plain"])).toBe(false);
  });

  it("separates files from folders and ignores strings", () => {
    const folder = dirEntry("Photos", []);
    const result = droppedItems([
      { kind: "file", getAsFile: () => new File(["x"], "a.txt"), webkitGetAsEntry: () => fileEntry("a.txt") },
      { kind: "file", getAsFile: () => null, webkitGetAsEntry: () => folder },
      { kind: "string", getAsFile: () => null },
    ]);
    expect(result.files.map((f) => f.name)).toEqual(["a.txt"]);
    expect(result.folders).toEqual([folder]);
  });

  it("reads a folder tree in batches, keeping empty folders", async () => {
    const tree = dirEntry("Trip", [fileEntry("a.jpg"), dirEntry("Day 2", [fileEntry("b.jpg")]), dirEntry("empty", [])]);
    const contents = await readFolder(tree);
    expect(contents.dirs).toEqual(["Trip", "Trip/Day 2", "Trip/empty"]);
    expect(contents.files.map((f) => f.relative)).toEqual(["Trip/a.jpg", "Trip/Day 2/b.jpg"]);
  });

  it("refuses folders with too many items", async () => {
    await expect(readFolder(dirEntry("Big", [fileEntry("1"), fileEntry("2"), fileEntry("3")]), 2)).rejects.toThrow("too_many");
  });

  it("rebuilds folders from a folder picker", () => {
    const f = new File(["x"], "a.jpg");
    Object.defineProperty(f, "webkitRelativePath", { value: "Trip/2024/a.jpg" });
    expect(pickedFolder([f])).toEqual({ files: [{ file: f, relative: "Trip/2024/a.jpg" }], dirs: ["Trip", "Trip/2024"] });
  });
});
