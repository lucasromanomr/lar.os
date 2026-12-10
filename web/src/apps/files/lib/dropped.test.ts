import { describe, expect, it } from "vitest";
import { carriesFiles, droppedFiles } from "./dropped";

const fileItem = (name: string, isDirectory = false) => ({
  kind: "file",
  getAsFile: () => new File(["x"], name),
  webkitGetAsEntry: () => ({ isDirectory }),
});

describe("dropped files", () => {
  it("detects file drags", () => {
    expect(carriesFiles(["Files"])).toBe(true);
    expect(carriesFiles(["text/plain"])).toBe(false);
  });

  it("keeps files and skips folders and strings", () => {
    const result = droppedFiles([fileItem("a.txt"), fileItem("Photos", true), { kind: "string", getAsFile: () => null }]);
    expect(result.files.map((f) => f.name)).toEqual(["a.txt"]);
    expect(result.skippedFolders).toBe(true);
  });
});
