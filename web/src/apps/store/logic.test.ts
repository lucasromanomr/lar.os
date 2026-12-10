import { describe, expect, it } from "vitest";
import type { AppDto } from "@/api/apps";
import { appUrl } from "@/lib/appUrl";
import { categoryGlyph, categoryName, installedByStoreId, paragraphs, searchTerm } from "./logic";

function app(id: string, source: AppDto["source"]): AppDto {
  return { id, name: id, icon: null, customName: false, customIcon: false, webPort: null, webPath: "/", source, version: null, installedAt: "", status: "running", presence: "running", progress: null, containers: [] };
}

describe("appUrl", () => {
  it("uses the page's host name with the app's port and path", () => {
    expect(appUrl(8096, "/", "lar.local")).toBe("http://lar.local:8096/");
    expect(appUrl(3000, "admin", "192.168.1.5")).toBe("http://192.168.1.5:3000/admin");
  });
  it("brackets IPv6 hosts and gives null without a port", () => {
    expect(appUrl(80, "/", "fe80::1")).toBe("http://[fe80::1]:80/");
    expect(appUrl(null, "/", "lar.local")).toBeNull();
  });
});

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
