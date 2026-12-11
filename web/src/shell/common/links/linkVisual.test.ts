import { describe, expect, it } from "vitest";
import { hostOf, linkIconSrc, linkPreviewSrc, normalizeUrl, toneFor } from "./linkVisual";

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

describe("link icon addresses", () => {
  const link = { id: 3, url: "http://192.168.1.1", icon: "favicon", iconUrl: null };

  it("asks the server for the picture, with a version that follows the choice", () => {
    const src = linkIconSrc(link);
    expect(src).toMatch(/^\/api\/v1\/links\/3\/icon\?v=\w+$/);
    expect(linkIconSrc({ ...link, url: "http://192.168.1.2" })).not.toBe(src);
    expect(linkIconSrc({ ...link, icon: "image", iconUrl: "https://x/l.png" })).not.toBe(src);
    expect(linkIconSrc({ ...link, icon: "glyph" })).toBeNull();
  });

  it("previews only what can be fetched", () => {
    expect(linkPreviewSrc("https://a.example", "favicon", "")).toBe("/api/v1/links/icon-preview?url=https%3A%2F%2Fa.example&icon=favicon");
    expect(linkPreviewSrc("https://a.example", "image", "https://cdn/l.png")).toContain("iconUrl=https%3A%2F%2Fcdn%2Fl.png");
    expect(linkPreviewSrc("https://a.example", "image", "")).toBeNull();
    expect(linkPreviewSrc("", "favicon", "")).toBeNull();
    expect(linkPreviewSrc("https://a.example", "glyph", "")).toBeNull();
  });
});
