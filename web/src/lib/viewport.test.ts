// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { relayout, settleViewport, watchViewport } from "./viewport";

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

describe("returning to the app", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    window.scrollTo = vi.fn(() => scrollBy(0)) as unknown as typeof window.scrollTo;
  });
  afterEach(() => vi.useRealTimers());

  it("settles a scroll the browser restored silently once the page is visible again", () => {
    const stop = watchViewport();
    vi.runAllTimers();
    scrollBy(47);
    document.dispatchEvent(new Event("visibilitychange"));
    vi.runAllTimers();
    expect(window.scrollY).toBe(0);
    stop();
  });

  it("lays the page out again when the window changes size", () => {
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => frames.push(cb));
    const stop = watchViewport();
    window.dispatchEvent(new Event("resize"));
    expect(document.documentElement.style.minHeight).toBe("calc(100% + 1px)");
    frames[0]?.(0);
    frames[1]?.(0);
    stop();
  });

  it("grows the root and marks it for two frames only", () => {
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => frames.push(cb));
    relayout();
    relayout();
    expect(document.documentElement.style.minHeight).toBe("calc(100% + 1px)");
    expect(document.documentElement.dataset.relayout).toBe("");
    expect(frames).toHaveLength(1);
    frames[0]?.(0);
    // Still on for the frame that paints it.
    expect(document.documentElement.style.minHeight).toBe("calc(100% + 1px)");
    expect(frames).toHaveLength(2);
    frames[1]?.(0);
    expect(document.documentElement.style.minHeight).toBe("");
    expect(document.documentElement.dataset.relayout).toBeUndefined();
  });
});

describe("native page zoom", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    window.scrollTo = vi.fn(() => scrollBy(0)) as unknown as typeof window.scrollTo;
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
    scrollBy(0);
  });

  it("preserves a zoomed pan across resume and settles again at normal scale", () => {
    const viewport = Object.assign(new EventTarget(), { scale: 2, offsetLeft: 50, offsetTop: 60 });
    vi.stubGlobal("visualViewport", viewport);
    const stop = watchViewport();
    scrollBy(60);
    document.dispatchEvent(new Event("visibilitychange"));
    window.dispatchEvent(new Event("pageshow"));
    viewport.dispatchEvent(new Event("scroll"));
    vi.runAllTimers();
    expect(window.scrollTo).not.toHaveBeenCalled();
    expect(window.scrollY).toBe(60);
    expect(document.documentElement.dataset.relayout).toBeUndefined();

    viewport.scale = 1;
    viewport.dispatchEvent(new Event("resize"));
    vi.runAllTimers();
    expect(window.scrollY).toBe(0);
    stop();
  });
});
