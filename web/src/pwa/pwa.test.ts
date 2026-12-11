// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { dismissedRecently, shouldOfferInstall } from "./pwaStore";

const base = { installed: false, canPrompt: false, manualIos: false, dismissed: false, updateReady: false };

describe("install offer", () => {
  it("shows only when installing is possible and not installed or dismissed", () => {
    expect(shouldOfferInstall(base)).toBe(false);
    expect(shouldOfferInstall({ ...base, canPrompt: true })).toBe(true);
    expect(shouldOfferInstall({ ...base, manualIos: true })).toBe(true);
    expect(shouldOfferInstall({ ...base, canPrompt: true, installed: true })).toBe(false);
    expect(shouldOfferInstall({ ...base, canPrompt: true, dismissed: true })).toBe(false);
  });

  it("forgets a dismissal after 30 days", () => {
    const now = Date.UTC(2026, 11, 10);
    expect(dismissedRecently(String(now - 86_400_000), now)).toBe(true);
    expect(dismissedRecently(String(now - 31 * 86_400_000), now)).toBe(false);
    expect(dismissedRecently(null, now)).toBe(false);
    expect(dismissedRecently("junk", now)).toBe(false);
  });
});
