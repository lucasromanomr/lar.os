import { describe, expect, it } from "vitest";
import type { FileIndex } from "@/api/files";
import { indexStatus } from "./indexStatus";

const index = (over: Partial<FileIndex>): FileIndex => ({ enabled: true, ready: true, activity: "idle", items: 18420, lastPass: null, ...over });

describe("indexStatus", () => {
  it("says what the index is doing", () => {
    expect(indexStatus(index({ enabled: false }))).toBe("Off: searches look through the folders each time.");
    expect(indexStatus(index({ activity: "paused" }))).toBe("Paused while the server is busy");
    expect(indexStatus(index({ ready: false, items: 12 }))).toBe("Indexing… 12 items so far");
    expect(indexStatus(index({}))).toBe("18,420 items");
    expect(indexStatus(index({ lastPass: "2026-12-11T05:00:00Z" }))).toMatch(/^18,420 items · updated /);
  });
});
