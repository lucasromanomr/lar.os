import { describe, expect, it } from "vitest";
import type { FileEntry } from "@/api/files";
import { sizeText, whereText } from "./infoText";

const folder: FileEntry = { name: "Trip", path: "Media/Trip", kind: "dir", sizeBytes: 4096, modified: "2026-12-10T00:00:00Z" };

describe("Get Info texts", () => {
  it("counts a folder's items, saying so when the count stopped early", () => {
    expect(sizeText(folder, undefined)).toBeNull();
    expect(sizeText(folder, { files: 3, folders: 1, bytes: 2048, truncated: false })).toMatch(/· 4 items$/);
    expect(sizeText(folder, { files: 3, folders: 1, bytes: 2048, truncated: true })).toMatch(/^At least/);
  });

  it("shows a file's own size and where it lives", () => {
    expect(sizeText({ ...folder, kind: "file", sizeBytes: 2048 }, undefined)).toMatch(/2/);
    expect(whereText("Media/Trip/a.jpg")).toBe("Media › Trip");
    expect(whereText("a.jpg")).toBe("Home");
  });
});
