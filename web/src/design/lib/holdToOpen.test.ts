// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PointerEvent as ReactPointerEvent } from "react";
import { HOLD_MS, HOLD_SLOP, holdToOpen } from "./holdToOpen";

const press = (el: HTMLElement, pointerType = "touch") =>
  holdToOpen({ pointerType, isPrimary: true, pointerId: 7, clientX: 100, clientY: 200, currentTarget: el } as unknown as ReactPointerEvent<HTMLElement>);

const moveTo = (x: number, y: number) => window.dispatchEvent(new PointerEvent("pointermove", { pointerId: 7, clientX: x, clientY: y }));

describe("holdToOpen", () => {
  let el: HTMLElement;
  let menu: ReturnType<typeof vi.fn<(at: number[]) => void>>;
  let cancel: ReturnType<typeof vi.fn<() => void>>;
  beforeEach(() => {
    vi.useFakeTimers();
    el = document.createElement("button");
    document.body.append(el);
    menu = vi.fn<(at: number[]) => void>();
    cancel = vi.fn<() => void>();
    el.addEventListener("contextmenu", (e) => menu([e.clientX, e.clientY]));
    el.addEventListener("pointercancel", cancel);
  });
  afterEach(() => {
    el.remove();
    vi.useRealTimers();
  });

  it("opens the menu at the press point after a still hold and ends the drag", () => {
    press(el);
    moveTo(100 + HOLD_SLOP - 2, 200);
    vi.advanceTimersByTime(HOLD_MS);
    expect(menu).toHaveBeenCalledWith([100, 200]);
    expect(cancel).toHaveBeenCalledOnce();
  });

  it("does nothing when the finger moves away or lifts early", () => {
    press(el);
    moveTo(100, 200 + HOLD_SLOP + 1);
    press(el);
    window.dispatchEvent(new PointerEvent("pointerup", { pointerId: 7 }));
    vi.advanceTimersByTime(HOLD_MS * 2);
    expect(menu).not.toHaveBeenCalled();
  });

  it("ignores the mouse, which has right-click", () => {
    press(el, "mouse");
    vi.advanceTimersByTime(HOLD_MS);
    expect(menu).not.toHaveBeenCalled();
  });

  it("swallows the click that follows the lift", () => {
    const click = vi.fn();
    el.addEventListener("click", click);
    press(el);
    vi.advanceTimersByTime(HOLD_MS);
    el.click();
    el.click();
    expect(click).toHaveBeenCalledOnce();
  });
});
