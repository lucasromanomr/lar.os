// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { isAtBottom, useStickToBottom } from "./useStickToBottom";

/** A box whose sizes the test sets, since happy-dom lays nothing out. */
function box(scrollHeight: number, clientHeight = 100) {
  const el = document.createElement("div");
  Object.defineProperty(el, "scrollHeight", { configurable: true, get: () => scrollHeight });
  Object.defineProperty(el, "clientHeight", { configurable: true, get: () => clientHeight });
  let top = 0;
  Object.defineProperty(el, "scrollTop", { configurable: true, get: () => top, set: (v: number) => {
    top = v;
  } });
  el.scrollTo = ((options: ScrollToOptions) => (top = options.top ?? top)) as typeof el.scrollTo;
  return el;
}

describe("useStickToBottom", () => {
  it("counts the last few pixels as the bottom", () => {
    expect(isAtBottom({ scrollTop: 880, scrollHeight: 1000, clientHeight: 100 })).toBe(true);
    expect(isAtBottom({ scrollTop: 500, scrollHeight: 1000, clientHeight: 100 })).toBe(false);
  });

  it("follows new content until scrolled up, and again after jump", () => {
    const el = box(1000);
    const { result, rerender } = renderHook(() => useStickToBottom<HTMLDivElement>());
    act(() => {
      result.current.ref.current = el;
    });
    rerender();
    expect(el.scrollTop).toBe(1000);
    el.scrollTop = 200;
    act(() => result.current.onScroll());
    expect(result.current.following).toBe(false);
    rerender();
    expect(el.scrollTop).toBe(200);
    act(() => result.current.jump());
    expect(result.current.following).toBe(true);
    expect(el.scrollTop).toBe(1000);
  });
});
