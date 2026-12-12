// @vitest-environment happy-dom
import { cleanup, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useAppBadge } from "./useAppBadge";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("installed app badge", () => {
  it("mirrors changes once and clears on zero and on sign-out", () => {
    const setAppBadge = vi.fn();
    const clearAppBadge = vi.fn();
    vi.stubGlobal("navigator", { setAppBadge, clearAppBadge });
    const view = renderHook(useAppBadge, { initialProps: 2 });
    view.rerender(2);
    view.rerender(0);
    expect(clearAppBadge).toHaveBeenCalledOnce();
    view.rerender(4);
    expect(setAppBadge.mock.calls).toEqual([[2], [4]]);
    view.unmount();
    expect(clearAppBadge).toHaveBeenCalledTimes(2);
  });

  it("leaves a platform without a way to clear a badge alone", () => {
    const setAppBadge = vi.fn();
    vi.stubGlobal("navigator", { setAppBadge });
    renderHook(useAppBadge, { initialProps: 8 });
    expect(setAppBadge).not.toHaveBeenCalled();
  });

  it("contains synchronous permission failures and rejected platform calls", () => {
    const setAppBadge = vi.fn().mockRejectedValue(new Error("denied"));
    const clearAppBadge = vi.fn(() => { throw new Error("denied"); });
    vi.stubGlobal("navigator", { setAppBadge, clearAppBadge });
    const view = renderHook(useAppBadge, { initialProps: 3 });
    view.unmount();
    expect(setAppBadge).toHaveBeenCalledOnce();
    expect(clearAppBadge).toHaveBeenCalledOnce();
  });
});
