import { describe, expect, it } from "vitest";
import { downloadsText, expiryText } from "./linkText";

describe("link texts", () => {
  const now = new Date("2026-12-10T12:00:00Z");

  it("describes the expiry", () => {
    expect(expiryText({ expiresAt: null }, now)).toBe("Never expires");
    expect(expiryText({ expiresAt: "2026-12-17T12:00:00Z" }, now)).toMatch(/^Expires /);
    expect(expiryText({ expiresAt: "2026-12-01T12:00:00Z" }, now)).toMatch(/^Expired /);
  });

  it("counts downloads with and without a limit", () => {
    expect(downloadsText({ downloads: 2, maxDownloads: null })).toBe("2 downloads");
    expect(downloadsText({ downloads: 2, maxDownloads: 10 })).toBe("2 of 10 downloads");
  });
});
