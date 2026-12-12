// @vitest-environment happy-dom
import type { PointerEvent as ReactPointerEvent } from "react";
import { describe, expect, it, vi } from "vitest";
import { startPointerDrag } from "./pointerDrag";

function start(button = 0) {
  const target = document.createElement("div");
  target.setPointerCapture = vi.fn();
  const preventDefault = vi.fn();
  const event = { button, currentTarget: target, pointerId: 7, clientX: 100, clientY: 50, preventDefault };
  const onMove = vi.fn();
  const onEnd = vi.fn();
  startPointerDrag(event as unknown as ReactPointerEvent<HTMLElement>, onMove, onEnd);
  const fire = (type: string, x: number, y: number, altKey = false) =>
    target.dispatchEvent(new PointerEvent(type, { pointerId: 7, clientX: x, clientY: y, altKey }));
  return { target, preventDefault, onMove, onEnd, fire };
}

describe("startPointerDrag", () => {
  it("ignores buttons other than the primary one", () => {
    const { target, preventDefault, onMove, fire } = start(2);
    fire("pointermove", 120, 60);
    expect(preventDefault).not.toHaveBeenCalled();
    expect(target.setPointerCapture).not.toHaveBeenCalled();
    expect(onMove).not.toHaveBeenCalled();
  });

  it("captures the pointer and reports offsets from the start point", () => {
    const { target, onMove, fire } = start();
    expect(target.setPointerCapture).toHaveBeenCalledWith(7);
    fire("pointermove", 130, 40, true);
    expect(onMove).toHaveBeenCalledWith({ dx: 30, dy: -10, clientX: 130, clientY: 40, altKey: true });
  });

  it("ends once on pointerup and stops listening", () => {
    const { onMove, onEnd, fire } = start();
    fire("pointerup", 110, 55);
    expect(onEnd).toHaveBeenCalledWith(expect.objectContaining({ dx: 10, dy: 5, cancelled: false }));
    fire("pointermove", 200, 200);
    fire("pointerup", 200, 200);
    expect(onMove).not.toHaveBeenCalled();
    expect(onEnd).toHaveBeenCalledOnce();
  });

  it("marks a gesture the browser cancelled", () => {
    const { onEnd, fire } = start();
    fire("pointercancel", 0, 0);
    expect(onEnd).toHaveBeenCalledWith(expect.objectContaining({ cancelled: true }));
  });
});
