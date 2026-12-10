import { describe, expect, it } from "vitest";
import { normalizeMac } from "./mac";

describe("normalizeMac", () => {
  it("accepts the three spellings", () => {
    expect(normalizeMac("3c:7c:3f:1a:22:9b")).toBe("3C:7C:3F:1A:22:9B");
    expect(normalizeMac("3C-7C-3F-1A-22-9B")).toBe("3C:7C:3F:1A:22:9B");
    expect(normalizeMac(" 3c7c3f1a229b ")).toBe("3C:7C:3F:1A:22:9B");
  });

  it("refuses malformed, zero, broadcast and multicast", () => {
    expect(normalizeMac("3c:7c:3f:1a:22")).toBeNull();
    expect(normalizeMac("00:00:00:00:00:00")).toBeNull();
    expect(normalizeMac("FF:FF:FF:FF:FF:FF")).toBeNull();
    expect(normalizeMac("01:00:5E:00:00:01")).toBeNull();
  });
});
