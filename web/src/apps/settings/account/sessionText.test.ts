import { describe, expect, it } from "vitest";
import type { SessionDto } from "@/api/generated/SessionDto";
import { relativeTime, sessionSubtitle, sessionTitle } from "./sessionText";

const NOW = Date.parse("2026-12-11T12:00:00Z");
const base: SessionDto = {
  id: 2, current: false, createdAt: "2026-12-01T00:00:00Z", lastSeenAt: "2026-12-11T11:55:00Z",
  expiresAt: "2027-01-01T00:00:00Z", ip: "192.168.8.20",
  userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 26_1 like Mac OS X) AppleWebKit/605.1.15 Version/26.1 Mobile/15E148 Safari/604.1",
};

describe("relativeTime", () => {
  it("picks the largest whole unit", () => {
    expect(relativeTime("2026-12-11T11:59:30Z", NOW, "en")).toBeNull();
    expect(relativeTime("2026-12-11T11:55:00Z", NOW, "en")).toBe("5 minutes ago");
    expect(relativeTime("2026-12-11T09:00:00Z", NOW, "en")).toBe("3 hours ago");
    expect(relativeTime("2026-12-10T12:00:00Z", NOW, "pt-BR")).toBe("ontem");
  });
});

describe("session texts", () => {
  it("titles by browser and system", () => {
    expect(sessionTitle(base)).toEqual({ key: "settings.account.sessions.browserOn", vars: { browser: "Safari", os: "iPhone" } });
    expect(sessionTitle({ ...base, userAgent: null })).toEqual({ key: "settings.account.sessions.unknown" });
    expect(sessionTitle({ ...base, userAgent: "Mozilla/5.0 (X11; Linux x86_64)" })).toEqual({ key: "settings.account.sessions.only", vars: { name: "Linux" } });
  });

  it("marks this device, else says when it was last used", () => {
    expect(sessionSubtitle({ ...base, current: true }, NOW, "en").key).toBe("settings.account.sessions.thisDevice");
    expect(sessionSubtitle(base, NOW, "en")).toEqual({ key: "settings.account.sessions.lastSeen", vars: { when: "5 minutes ago", ip: "192.168.8.20" } });
    expect(sessionSubtitle({ ...base, lastSeenAt: "2026-12-11T11:59:50Z" }, NOW, "en").key).toBe("settings.account.sessions.activeNow");
  });
});
