import { describe, expect, it } from "vitest";
import { isStaleChunkError, mayReload, noteOpening, reloadTarget } from "./staleBuild";

describe("stale build reload", () => {
  it("reloads the first time and again only after a quiet window", () => {
    expect(mayReload(null, 1_000_000)).toBe(true);
    expect(mayReload("990000", 1_000_000)).toBe(false);
    expect(mayReload("900000", 1_000_000)).toBe(true);
  });

  it("reopens the app that was just starting", () => {
    noteOpening("store");
    expect(reloadTarget(Date.now())).toBe("/?open=store");
    expect(reloadTarget(Date.now() + 60_000)).toBeNull();
  });

  it("recognises missing code files in each browser, nothing else", () => {
    expect(isStaleChunkError(new TypeError("Importing a module script failed."))).toBe(true);
    expect(isStaleChunkError(new TypeError("Failed to fetch dynamically imported module: /assets/Store-x.js"))).toBe(true);
    expect(isStaleChunkError(new Error("Cannot read properties of undefined"))).toBe(false);
  });
});
