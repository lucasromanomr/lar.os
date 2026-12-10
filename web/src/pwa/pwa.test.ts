// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { zoomBlocker } from "./noZoom";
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

describe("zoomBlocker", () => {
  // The handler on the element itself: happy-dom does not bubble every event type to document.
  const fire = (event: Event, target: Element = document.body) => {
    target.addEventListener(event.type, zoomBlocker);
    target.dispatchEvent(event);
    target.removeEventListener(event.type, zoomBlocker);
    return event.defaultPrevented;
  };

  it("stops Ctrl+wheel and pinch gestures but not plain scrolling", () => {
    expect(fire(Object.assign(new Event("wheel", { cancelable: true }), { ctrlKey: true }))).toBe(true);
    expect(fire(Object.assign(new Event("wheel", { cancelable: true }), { ctrlKey: false }))).toBe(false);
    expect(fire(new Event("gesturestart", { cancelable: true }))).toBe(true);
  });

  it("leaves elements that allow zoom alone", () => {
    const viewer = document.createElement("div");
    viewer.dataset.allowZoom = "";
    document.body.append(viewer);
    expect(fire(new Event("gesturestart", { cancelable: true }), viewer)).toBe(false);
  });
});
