import { describe, expect, it } from "vitest";
import { DEFAULT_FILTERS, hasFilters, isDeepSearch, resultFolder, searchParams } from "./search";

describe("search", () => {
  it("asks the server only for subfolder searches of 2+ characters", () => {
    expect(isDeepSearch("ab", DEFAULT_FILTERS)).toBe(true);
    expect(isDeepSearch(" a ", DEFAULT_FILTERS)).toBe(false);
    expect(isDeepSearch("ab", { ...DEFAULT_FILTERS, scope: "folder" })).toBe(false);
  });

  it("turns the filters into query parameters", () => {
    expect(searchParams("Docs", " relatório ", DEFAULT_FILTERS)).toBe("path=Docs&q=relat%C3%B3rio");
    const all = searchParams("", "ab", { scope: "subfolders", kind: "image", size: "10mb", date: "7" });
    expect(all).toBe("path=&q=ab&kind=image&minBytes=10485760&withinDays=7");
    expect(hasFilters(DEFAULT_FILTERS)).toBe(false);
    expect(hasFilters({ ...DEFAULT_FILTERS, date: "30" })).toBe(true);
  });

  it("names a result's folder relative to where the search started", () => {
    expect(resultFolder({ path: "Docs/a.pdf" }, "Docs")).toBe("");
    expect(resultFolder({ path: "Docs/Old/a.pdf" }, "Docs")).toBe("Old");
    expect(resultFolder({ path: "Docs/Old/a.pdf" }, "")).toBe("Docs/Old");
  });
});
