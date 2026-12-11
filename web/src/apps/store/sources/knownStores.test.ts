import { describe, expect, it } from "vitest";
import { KNOWN_STORES, isAdded, sourcesById } from "./knownStores";

describe("KNOWN_STORES", () => {
  it("has unique ids and https addresses", () => {
    expect(new Set(KNOWN_STORES.map((s) => s.id)).size).toBe(KNOWN_STORES.length);
    expect(KNOWN_STORES.every((s) => s.url.startsWith("https://") && s.website.startsWith("https://"))).toBe(true);
  });

  it("knows which ones are added by address", () => {
    const bear = KNOWN_STORES[0]!;
    expect(isAdded(bear, [bear.url])).toBe(true);
    expect(isAdded(bear, [])).toBe(false);
  });
});

describe("sourcesById", () => {
  it("maps ids to sources", () => {
    expect(sourcesById([{ id: "bigbear", name: "Big Bear" }]).get("bigbear")?.name).toBe("Big Bear");
  });
});
