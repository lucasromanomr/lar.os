import { describe, expect, it } from "vitest";
import { sharedState } from "./useSharedItem";

const item = { name: "a.txt", isFolder: false, sizeBytes: 3, modified: "2026-12-10T00:00:00Z" };

describe("sharedState", () => {
  it("is locked while a password is needed", () => {
    expect(sharedState({ locked: true, expiresAt: null, item: null })).toEqual({ kind: "locked", expiresAt: null });
  });

  it("is ready once the item is known", () => {
    expect(sharedState({ locked: false, expiresAt: "2026-12-20T00:00:00Z", item })).toEqual({
      kind: "ready",
      item,
      expiresAt: "2026-12-20T00:00:00Z",
    });
  });

  it("never shows an empty item as ready", () => {
    expect(sharedState({ locked: false, expiresAt: null, item: null }).kind).toBe("locked");
  });
});
