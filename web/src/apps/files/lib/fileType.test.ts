import { describe, expect, it } from "vitest";
import type { FileEntry } from "@/api/files";
import { fileType, isAudio, isPdf, isPreviewable } from "./fileType";
import { nextSort, sortEntries } from "./sort";

const entry = (name: string, kind: FileEntry["kind"] = "file", sizeBytes = 0, modified = "2026-01-01T00:00:00Z"): FileEntry => ({
  name,
  path: name,
  kind,
  sizeBytes,
  modified,
});

describe("fileType", () => {
  it("classifies by extension", () => {
    expect(fileType(entry("a.JPG"))).toBe("image");
    expect(fileType(entry("Photos", "dir"))).toBe("folder");
    expect(fileType(entry("movie.mkv"))).toBe("video");
    expect(fileType(entry("notes"))).toBe("other");
    expect(isPreviewable(entry("a.webp"))).toBe(true);
    expect(isPreviewable(entry("a.heic"))).toBe(false);
    expect(isAudio(entry("song.FLAC"))).toBe(true);
    expect(isAudio(entry("clip.mp4"))).toBe(false);
    expect(isPdf(entry("Invoice.PDF"))).toBe(true);
    expect(isPdf(entry("x.pdf", "dir"))).toBe(false);
    expect(isPreviewable(entry("x.png", "dir"))).toBe(false);
  });

  it("ignores names that match inherited object keys", () => {
    expect(fileType(entry("note.constructor"))).toBe("other");
    expect(fileType(entry("x.__proto__"))).toBe("other");
  });
});

describe("sortEntries", () => {
  const list = [entry("b.txt", "file", 10, "2026-03-01T00:00:00Z"), entry("Zeta", "dir"), entry("a10.txt", "file", 5), entry("a2.txt", "file", 50), entry("alpha", "dir")];

  it("keeps folders first and sorts names naturally", () => {
    expect(sortEntries(list, { key: "name", ascending: true }).map((e) => e.name)).toEqual(["alpha", "Zeta", "a2.txt", "a10.txt", "b.txt"]);
    expect(sortEntries(list, { key: "name", ascending: false }).map((e) => e.name)).toEqual(["Zeta", "alpha", "b.txt", "a10.txt", "a2.txt"]);
  });

  it("mixes folders with files when folders-first is off", () => {
    expect(sortEntries(list, { key: "name", ascending: true }, false).map((e) => e.name)).toEqual(["a2.txt", "a10.txt", "alpha", "b.txt", "Zeta"]);
  });

  it("sorts by size and date", () => {
    expect(sortEntries(list, { key: "size", ascending: false }).map((e) => e.name).slice(2)).toEqual(["a2.txt", "b.txt", "a10.txt"]);
    expect(sortEntries(list, { key: "modified", ascending: false }).map((e) => e.name)[2]).toBe("b.txt");
  });

  it("flips the direction on the same column", () => {
    expect(nextSort({ key: "name", ascending: true }, "name")).toEqual({ key: "name", ascending: false });
    expect(nextSort({ key: "name", ascending: false }, "size")).toEqual({ key: "size", ascending: true });
  });
});
