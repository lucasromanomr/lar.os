import { describe, expect, it } from "vitest";
import type { DdnsDto } from "@/api/generated/DdnsDto";
import { asProvider, ddnsBadge, failureKey } from "./ddnsView";

const base: DdnsDto = {
  provider: "duckdns", hostname: "casa", fullName: "casa.duckdns.org", enabled: true,
  status: { ip: null, updatedAt: null, checkedAt: null, error: null },
};

describe("ddnsView", () => {
  it("picks the badge from the state", () => {
    expect(ddnsBadge(base).label).toBe("settings.remote.ddns.waiting");
    expect(ddnsBadge({ ...base, enabled: false }).tone).toBe("neutral");
    expect(ddnsBadge({ ...base, status: { ...base.status, updatedAt: "2026-01-01T00:00:00Z" } }).tone).toBe("success");
    expect(ddnsBadge({ ...base, status: { ...base.status, error: "ddns_refused" } }).tone).toBe("danger");
  });

  it("words known failure codes and falls back for others", () => {
    expect(failureKey("ddns_refused")).toBe("errors.ddnsRefused");
    expect(failureKey("something_else")).toBe("settings.remote.ddns.failed");
  });

  it("narrows provider names", () => {
    expect(asProvider("cloudflare")).toBe("cloudflare");
    expect(asProvider("other")).toBe("duckdns");
  });
});
