import { describe, expect, it } from "vitest";
import { ApiError } from "@/api/client";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { headline, pollDelay, progressPercent, statusErrorKey, statusErrorText, updateErrorKey } from "./updateLogic";

const BASE: UpdateStatusDto = {
  enabled: true,
  currentVersion: "0.1.0",
  channel: "stable",
  latest: null,
  updateAvailable: false,
  autoInstall: false,
  lastCheckedAt: null,
  state: "idle",
  progress: null,
  errorCode: null, retryAt: null,
};
const LATEST = { version: "0.2.0", publishedAt: null, notesUrl: "https://github.test", notes: "" };

describe("pollDelay", () => {
  it("looks again only while something runs", () => {
    expect(pollDelay(null)).toBeUndefined();
    expect(pollDelay(BASE)).toBeUndefined();
    expect(pollDelay({ ...BASE, state: "failed" })).toBeUndefined();
    expect(pollDelay({ ...BASE, state: "downloading" })).toBe(1000);
    expect(pollDelay({ ...BASE, state: "installing" })).toBe(3000);
  });
});

describe("progressPercent", () => {
  it("rounds and clamps", () => {
    expect(progressPercent({ ...BASE, progress: 0.426 })).toBe(43);
    expect(progressPercent({ ...BASE, progress: 1.4 })).toBe(100);
    expect(progressPercent(BASE)).toBe(0);
  });
});

describe("headline", () => {
  it("says off, unchecked, available or up to date", () => {
    expect(headline({ ...BASE, enabled: false }).key).toBe("settings.update.off");
    expect(headline(BASE).key).toBe("settings.update.notChecked");
    expect(headline({ ...BASE, latest: LATEST, updateAvailable: true })).toEqual({ key: "settings.update.available", version: "0.2.0" });
    expect(headline({ ...BASE, latest: LATEST }).key).toBe("settings.update.upToDate");
  });
});

describe("error keys", () => {
  it("words the update codes and falls back for unknown ones", () => {
    expect(statusErrorKey("update_checksum_mismatch")).toBe("errors.updateChecksumMismatch");
    expect(statusErrorKey("unavailable")).toBe("settings.error.generic");
    expect(statusErrorText("update_checksum_mismatch", null)).toBe("The downloaded update was damaged and was discarded. Try again.");
    expect(statusErrorText("something_new", null)).toBe("Something went wrong. Try again.");
    expect(updateErrorKey(new ApiError(503, "updates_disabled", "off"))).toBe("errors.updatesDisabled");
    expect(updateErrorKey(new ApiError(0, "network", "down"))).toBe("settings.error.network");
  });

  it("uses the check failure message when GitHub's retry time cannot be displayed", () => {
    expect(updateErrorKey(new ApiError(429, "update_rate_limited", "", { retryAt: "invalid" }))).toBe("errors.updateCheckFailed");
    expect(statusErrorText("update_rate_limited", null)).toBe("Could not reach GitHub to check for updates. Try again later.");
  });
});
