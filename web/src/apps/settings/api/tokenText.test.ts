import { describe, expect, it } from "vitest";
import type { ApiTokenDto } from "@/api/generated/ApiTokenDto";
import { curlExample, mcpCommand, mcpUrl, expiryText, isExpired, lastUseText, lifetimeText, modeKey } from "./tokenText";

const NOW = Date.parse("2026-12-11T12:00:00Z");
const token = (over: Partial<ApiTokenDto>): ApiTokenDto => ({
  id: 1, name: "Claude", scope: "read", simulate: false, confirmAll: false, skipApproval: false, hint: "abcd", createdAt: "2026-12-01T00:00:00Z", expiresAt: null, lastUsedAt: null, ...over,
});

describe("tokenText", () => {
  it("names the mode of tokens that act", () => {
    expect(modeKey(token({ simulate: true }))).toBeNull();
    expect(modeKey(token({ scope: "act" }))).toBeNull();
    expect(modeKey(token({ scope: "act", confirmAll: true }))).toBe("settings.api.mode.confirmAll");
    expect(modeKey(token({ scope: "act", confirmAll: true, simulate: true }))).toBe("settings.api.mode.simulate");
    expect(modeKey(token({ scope: "act", skipApproval: true }))).toBe("settings.api.mode.skipApproval");
    expect(modeKey(token({ scope: "act", skipApproval: true, confirmAll: true }))).toBe("settings.api.mode.confirmAll");
  });

  it("words the expiry", () => {
    expect(expiryText(token({}), NOW, "en")).toEqual({ key: "settings.api.expiry.never" });
    expect(expiryText(token({ expiresAt: "2026-12-14T11:00:00Z" }), NOW, "en")).toEqual({ key: "settings.api.expiry.in", vars: { when: "in 3 days" } });
    const old = token({ expiresAt: "2026-12-10T00:00:00Z" });
    expect(isExpired(old, NOW)).toBe(true);
    expect(expiryText(old, NOW, "en")).toEqual({ key: "settings.api.expiry.expired" });
  });

  it("words the last use", () => {
    expect(lastUseText(token({}), NOW, "en").key).toBe("settings.api.used.never");
    expect(lastUseText(token({ lastUsedAt: "2026-12-11T11:59:40Z" }), NOW, "en").key).toBe("settings.api.used.now");
    expect(lastUseText(token({ lastUsedAt: "2026-12-11T10:00:00Z" }), NOW, "en")).toEqual({ key: "settings.api.used.at", vars: { when: "2 hours ago" } });
  });

  it("names lifetimes and builds the example call", () => {
    expect(lifetimeText(null).key).toBe("settings.api.lifetime.never");
    expect(lifetimeText(365).key).toBe("settings.api.lifetime.year");
    expect(lifetimeText(30)).toEqual({ key: "settings.api.lifetime.days", vars: { count: 30 } });
    expect(curlExample("https://lar.local", "lar_x")).toBe('curl -H "Authorization: Bearer lar_x" https://lar.local/api/v1/system/summary');
  });

  it("builds the MCP address and command", () => {
    expect(mcpUrl("https://lar.local")).toBe("https://lar.local/api/v1/mcp");
    expect(mcpCommand("https://lar.local", "lar_x")).toBe('claude mcp add --transport http laros https://lar.local/api/v1/mcp --header "Authorization: Bearer lar_x"');
  });
});
