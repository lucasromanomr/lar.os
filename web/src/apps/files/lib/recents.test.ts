import { describe, expect, it } from "vitest";
import type { FileEntry } from "@/api/files";
import { MAX_RECENTS, parseRecents, pickRecents, recentFolders, withOpened } from "./recents";

const file = (path: string): FileEntry => ({ name: path.split("/").pop() ?? path, path, kind: "file", sizeBytes: 1, modified: "2026-12-10T00:00:00Z" });

describe("recents", () => {
  it("moves a reopened file to the front and keeps the cap", () => {
    const list = withOpened(withOpened([], "a", 1), "b", 2);
    expect(withOpened(list, "a", 3).map((r) => r.path)).toEqual(["a", "b"]);
    let many: ReturnType<typeof withOpened> = [];
    for (let i = 0; i < MAX_RECENTS + 5; i++) many = withOpened(many, `f${i}`, i);
    expect(many).toHaveLength(MAX_RECENTS);
    expect(many[0]?.path).toBe(`f${MAX_RECENTS + 4}`);
  });

  it("survives bad storage", () => {
    expect(parseRecents("nope")).toEqual([]);
    expect(parseRecents('[{"path":"a","openedAt":1},{"path":3}]')).toEqual([{ path: "a", openedAt: 1 }]);
  });

  it("keeps only files that still exist, newest first", () => {
    const recents = [{ path: "Docs/b.pdf", openedAt: 2 }, { path: "gone.txt", openedAt: 1 }, { path: "Docs/a.txt", openedAt: 0 }];
    expect(recentFolders(recents)).toEqual(["Docs", ""]);
    expect(pickRecents(recents, [file("Docs/a.txt"), file("Docs/b.pdf")]).map((e) => e.path)).toEqual(["Docs/b.pdf", "Docs/a.txt"]);
  });
});
