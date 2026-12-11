import { describe, expect, it } from "vitest";
import type { StoreAppSummaryDto } from "@/api/apps";
import { DEFAULT_OPTIONS, activeFilterCount, keepListed, serverQuery } from "./filters";

function app(id: string, storeId: string): StoreAppSummaryDto {
  return { id, storeId, name: id, tagline: "", category: "Media", developer: "", icon: "", thumbnail: null, architectures: [], version: "1", webPort: null, updatedAt: null, runsHere: true, systemAccess: false };
}

const apps = [app("films", "casaos"), app("bigbear-tunes", "bigbear"), app("notes", "casaos")];

describe("serverQuery", () => {
  it("asks for nothing extra by default", () => {
    expect(serverQuery(DEFAULT_OPTIONS, "casaos", false)).toEqual({});
  });

  it("turns official into the built-in store, unless a store is picked", () => {
    expect(serverQuery({ ...DEFAULT_OPTIONS, origin: "official" }, "casaos", false)).toEqual({ source: "casaos" });
    expect(serverQuery({ ...DEFAULT_OPTIONS, origin: "official", source: "bigbear" }, "casaos", false)).toEqual({ source: "bigbear" });
  });

  it("passes sort, processors and system access", () => {
    const options = { ...DEFAULT_OPTIONS, sort: "updated", noSystemAccess: true } as const;
    expect(serverQuery(options, "casaos", true)).toEqual({ arch: "all", sort: "updated", access: "none" });
  });
});

describe("keepListed", () => {
  it("keeps every app by default", () => {
    expect(keepListed(apps, DEFAULT_OPTIONS, "casaos", new Set(["films"]))).toHaveLength(3);
  });

  it("keeps only added stores for third party", () => {
    const kept = keepListed(apps, { ...DEFAULT_OPTIONS, origin: "thirdParty" }, "casaos", new Set());
    expect(kept.map((a) => a.id)).toEqual(["bigbear-tunes"]);
  });

  it("hides installed apps when asked", () => {
    const kept = keepListed(apps, { ...DEFAULT_OPTIONS, hideInstalled: true }, "casaos", new Set(["films"]));
    expect(kept.map((a) => a.id)).toEqual(["bigbear-tunes", "notes"]);
  });
});

describe("activeFilterCount", () => {
  it("counts the menu's filters that are on", () => {
    expect(activeFilterCount(DEFAULT_OPTIONS)).toBe(0);
    expect(activeFilterCount({ ...DEFAULT_OPTIONS, origin: "thirdParty", hideInstalled: true })).toBe(2);
  });
});
