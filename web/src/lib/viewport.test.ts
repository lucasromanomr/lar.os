// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { relayout, resetZoom, settleViewport, watchViewport } from "./viewport";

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

describe("resetZoom", () => {
  beforeEach(() => {
    document.head.innerHTML = '<meta name="viewport" content="width=device-width, maximum-scale=1">';
    document.body.innerHTML = "<input id=field>";
  });
  afterEach(() => {
    Object.defineProperty(window, "visualViewport", { configurable: true, value: undefined });
  });

  const zoom = (scale: number) => Object.defineProperty(window, "visualViewport", { configurable: true, value: { scale } });

  it("rewrites the viewport tag when the page is zoomed, keeping its content", () => {
    zoom(1.8);
    const meta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
    const writes: string[] = [];
    if (meta) {
      const proto = Object.getOwnPropertyDescriptor(HTMLMetaElement.prototype, "content");
      Object.defineProperty(meta, "content", {
        configurable: true,
        get: () => proto?.get?.call(meta) as string,
        set: (v: string) => {
          writes.push(v);
          proto?.set?.call(meta, v);
        },
      });
    }
    expect(resetZoom()).toBe(true);
    expect(writes).toEqual(["width=device-width, maximum-scale=1, minimum-scale=1", "width=device-width, maximum-scale=1"]);
  });

  it("does nothing at scale 1 or while typing", () => {
    zoom(1);
    expect(resetZoom()).toBe(false);
    zoom(2);
    document.getElementById("field")?.focus();
    expect(resetZoom()).toBe(false);
  });
});
