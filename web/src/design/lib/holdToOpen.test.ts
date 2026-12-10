// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PointerEvent as ReactPointerEvent } from "react";
import { HOLD_MS, HOLD_SLOP, holdToOpen } from "./holdToOpen";
import { placementOf } from "./menuPlacement";

const press = (el: HTMLElement, pointerType = "touch") =>
  holdToOpen({ pointerType, isPrimary: true, pointerId: 7, clientX: 100, clientY: 200, currentTarget: el } as unknown as ReactPointerEvent<HTMLElement>);

const moveTo = (x: number, y: number) => window.dispatchEvent(new PointerEvent("pointermove", { pointerId: 7, clientX: x, clientY: y }));

describe("holdToOpen", () => {
  let el: HTMLElement;
  let menu: ReturnType<typeof vi.fn<(at: unknown[]) => void>>;
  let cancel: ReturnType<typeof vi.fn<() => void>>;
  beforeEach(() => {
    vi.useFakeTimers();
    el = document.createElement("button");
    document.body.append(el);
    menu = vi.fn<(at: unknown[]) => void>();
    cancel = vi.fn<() => void>();
    el.addEventListener("contextmenu", (e) => menu([placementOf(e).side, placementOf(e).lift ? 1 : 0]));
    el.addEventListener("pointercancel", cancel);
  });
  afterEach(() => {
    el.remove();
    vi.useRealTimers();
  });

  it("opens the menu beside the pressed element after a still hold and ends the drag", () => {
    press(el);
    moveTo(100 + HOLD_SLOP - 2, 200);
    vi.advanceTimersByTime(HOLD_MS);
    expect(menu).toHaveBeenCalledWith(["bottom", 1]);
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

describe("holdToOpen in nested areas", () => {
  it("leaves a press inside an inner area to that area", () => {
    vi.useFakeTimers();
    const outer = document.createElement("div");
    const inner = document.createElement("button");
    outer.dataset.menuArea = "";
    inner.dataset.menuArea = "";
    outer.append(inner);
    document.body.append(outer);
    const menu = vi.fn<() => void>();
    outer.addEventListener("contextmenu", menu);
    holdToOpen({ pointerType: "touch", isPrimary: true, pointerId: 1, clientX: 0, clientY: 0, currentTarget: outer, target: inner } as unknown as ReactPointerEvent<HTMLElement>);
    vi.advanceTimersByTime(HOLD_MS);
    expect(menu).not.toHaveBeenCalled();
    outer.remove();
    vi.useRealTimers();
  });
});
