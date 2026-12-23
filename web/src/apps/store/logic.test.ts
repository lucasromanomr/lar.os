import { describe, expect, it } from "vitest";
import type { AppDto } from "@/api/apps";
import { categoryGlyph, categoryName, installedByStoreId, paragraphs, searchTerm } from "./logic";

function app(id: string, source: AppDto["source"]): AppDto {
  return { id, name: id, icon: null, customName: false, customIcon: false, openInWindow: false, webPort: null, publicHost: null, webPath: "/", webScheme: "http", source, version: null, installedAt: "", status: "running", presence: "running", progress: null, containers: [] };
}

describe("installedByStoreId", () => {
  it("matches store apps by store id and others by their own id", () => {
    const map = installedByStoreId([app("films", { kind: "store", storeId: "movie-night" }), app("dns", { kind: "custom" })]);
    expect(map.get("movie-night")?.id).toBe("films");
    expect(map.get("dns")?.id).toBe("dns");
    expect(map.has("other")).toBe(false);
  });
});

describe("text helpers", () => {
  it("asks the server only for two or more characters", () => {
    expect(searchTerm(" a ")).toBeUndefined();
    expect(searchTerm(" pl ")).toBe("pl");
  });
  it("splits paragraphs on blank lines", () => {
    expect(paragraphs("one\nline\n\n  two \n\n\n")).toEqual(["one\nline", "two"]);
  });
  it("falls back to a neutral glyph", () => {
    expect(categoryGlyph(" MEDIA ").tone).toBe("pink");
    expect(categoryGlyph("Unheard of").tone).toBe("graphite");
  });
});

describe("categoryName", () => {
  it("translates known catalog categories and keeps unknown ones", () => {
    expect(categoryName("Home Automation")).toBe("Home Automation");
    expect(categoryName("media")).toBe("Media");
    expect(categoryName("Quantum")).toBe("Quantum");
  });
});
