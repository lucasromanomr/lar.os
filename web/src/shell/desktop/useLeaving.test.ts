// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useLeaving } from "./useLeaving";

describe("useLeaving", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("applies the change once, when the animation ends", () => {
    const apply = vi.fn<(id: string, kind: string) => void>();
    const { result } = renderHook(() => useLeaving(apply));
    act(() => result.current.start("files", "close"));
    act(() => result.current.start("files", "close"));
    expect(result.current.leaving.get("files")).toBe("close");
    expect(apply).not.toHaveBeenCalled();
    act(() => result.current.settle("files"));
    act(() => vi.runAllTimers());
    expect(apply).toHaveBeenCalledExactlyOnceWith("files", "close");
    expect(result.current.leaving.size).toBe(0);
  });

  it("falls back to a timer when no animation ends", () => {
    const apply = vi.fn<(id: string, kind: string) => void>();
    const { result } = renderHook(() => useLeaving(apply));
    act(() => result.current.start("monitor", "minimize"));
    act(() => vi.advanceTimersByTime(600));
    expect(apply).toHaveBeenCalledWith("monitor", "minimize");
  });
});
