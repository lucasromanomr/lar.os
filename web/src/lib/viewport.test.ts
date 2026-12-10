// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { settleViewport, watchViewport } from "./viewport";

function scrollBy(y: number) {
  Object.defineProperty(window, "scrollY", { configurable: true, value: y });
  document.documentElement.scrollTop = y;
}

describe("settleViewport", () => {
  beforeEach(() => {
    window.scrollTo = vi.fn(() => scrollBy(0)) as unknown as typeof window.scrollTo;
    document.body.innerHTML = "<input id=field><button id=other>x</button>";
  });
  afterEach(() => scrollBy(0));

  it("undoes a leftover document scroll", () => {
    scrollBy(120);
    expect(settleViewport()).toBe(true);
    expect(window.scrollTo).toHaveBeenCalledWith(0, 0);
    expect(window.scrollY).toBe(0);
  });

  it("does nothing when the page is in place", () => {
    expect(settleViewport()).toBe(false);
    expect(window.scrollTo).not.toHaveBeenCalled();
  });

  it("leaves the scroll alone while a text field has focus", () => {
    scrollBy(80);
    document.getElementById("field")?.focus();
    expect(settleViewport()).toBe(false);
    document.getElementById("other")?.focus();
    expect(settleViewport()).toBe(true);
  });
});

describe("watchViewport", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    window.scrollTo = vi.fn(() => scrollBy(0)) as unknown as typeof window.scrollTo;
  });
  afterEach(() => vi.useRealTimers());

  it("settles again after a rotation, also once the browser reports late", () => {
    const stop = watchViewport();
    vi.runAllTimers();
    scrollBy(200);
    window.dispatchEvent(new Event("orientationchange"));
    vi.advanceTimersByTime(130);
    expect(window.scrollY).toBe(0);
    scrollBy(40); // the browser moves the page once more after the rotation ends
    vi.advanceTimersByTime(600);
    expect(window.scrollY).toBe(0);
    stop();
    scrollBy(10);
    window.dispatchEvent(new Event("resize"));
    vi.runAllTimers();
    expect(window.scrollY).toBe(10);
  });
});
