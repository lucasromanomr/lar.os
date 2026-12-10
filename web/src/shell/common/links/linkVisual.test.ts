import { describe, expect, it } from "vitest";
import { hostOf, normalizeUrl, toneFor } from "./linkVisual";

describe("normalizeUrl", () => {
  it("adds https to a bare host and keeps explicit schemes", () => {
    expect(normalizeUrl(" router.local/admin ")).toBe("https://router.local/admin");
    expect(normalizeUrl("192.168.1.1:8080")).toBe("https://192.168.1.1:8080");
    expect(normalizeUrl("http://nas.local")).toBe("http://nas.local");
    expect(normalizeUrl("javascript:alert(1)")).toBe("javascript:alert(1)");
    expect(normalizeUrl("  ")).toBe("");
    expect(normalizeUrl("localhost:3000")).toBe("https://localhost:3000");
    expect(normalizeUrl("homeassistant.local:8123/lovelace")).toBe("https://homeassistant.local:8123/lovelace");
  });
});

describe("hostOf", () => {
  it("keeps host and port and drops www", () => {
    expect(hostOf("https://www.example.com/a?b#c")).toBe("example.com");
    expect(hostOf("http://192.168.1.1:8080/x")).toBe("192.168.1.1:8080");
  });
});

describe("toneFor", () => {
  it("is stable per host and ignores the path and case", () => {
    expect(toneFor("https://Example.com/a")).toBe(toneFor("http://example.com/b"));
    expect(typeof toneFor("https://x.y")).toBe("string");
  });
});
