// @vitest-environment happy-dom
import { renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { isPullDown, PULL_PX, usePullDown } from "./usePullDown";

const touch = (type: string, x: number, y: number) => new PointerEvent(type, { pointerType: "touch", isPrimary: true, pointerId: 1, clientX: x, clientY: y });

describe("isPullDown", () => {
  it("needs a long, mostly vertical move down", () => {
    expect(isPullDown(0, PULL_PX)).toBe(true);
    expect(isPullDown(10, PULL_PX - 1)).toBe(false);
    expect(isPullDown(40, PULL_PX)).toBe(false);
    expect(isPullDown(0, -PULL_PX)).toBe(false);
  });
});

describe("usePullDown", () => {
  it("fires once per touch drag down, and not while disabled", () => {
    const element = document.createElement("div");
    const onPull = vi.fn();
    let enabled = true;
    renderHook(() => usePullDown({ current: element }, () => enabled, onPull));
    element.dispatchEvent(touch("pointerdown", 100, 100));
    element.dispatchEvent(touch("pointermove", 102, 180));
    element.dispatchEvent(touch("pointermove", 102, 240));
    expect(onPull).toHaveBeenCalledOnce();
    enabled = false;
    element.dispatchEvent(touch("pointerdown", 100, 100));
    element.dispatchEvent(touch("pointermove", 100, 200));
    expect(onPull).toHaveBeenCalledOnce();
  });

  it("ignores the mouse", () => {
    const element = document.createElement("div");
    const onPull = vi.fn();
    renderHook(() => usePullDown({ current: element }, () => true, onPull));
    element.dispatchEvent(new PointerEvent("pointerdown", { pointerType: "mouse", isPrimary: true, clientX: 0, clientY: 0 }));
    element.dispatchEvent(new PointerEvent("pointermove", { pointerType: "mouse", isPrimary: true, clientX: 0, clientY: 200 }));
    expect(onPull).not.toHaveBeenCalled();
  });
});
