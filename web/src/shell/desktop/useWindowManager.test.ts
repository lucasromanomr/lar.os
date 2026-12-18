// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { loadGeometry } from "./persistence";
import { useWindowManager } from "./useWindowManager";

const bounds = { width: 1440, height: 900 };

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  vi.useRealTimers();
  localStorage.clear();
});

const ids = (result: { current: ReturnType<typeof useWindowManager> }) => result.current.state.windows.map((w) => w.id);

describe("useWindowManager", () => {
  it("opens known apps once and ignores unknown ids", () => {
    const { result } = renderHook(() => useWindowManager(bounds));
    act(() => result.current.open("files"));
    act(() => result.current.open("terminal"));
    act(() => result.current.open("files"));
    act(() => result.current.open("nope"));
    expect(ids(result)).toEqual(["files", "terminal"]);
    expect(result.current.top?.id).toBe("files");
  });

  it("closes only after the closing animation, and remembers where the window was", () => {
    const { result } = renderHook(() => useWindowManager(bounds));
    act(() => result.current.open("files"));
    const rect = { x: 100, y: 80, w: 700, h: 500 };
    act(() => result.current.move("files", rect));
    act(() => result.current.close("files"));
    expect(result.current.leaving.get("files")).toBe("close");
    expect(ids(result)).toEqual(["files"]);
    act(() => result.current.settle("files"));
    expect(ids(result)).toEqual([]);
    expect(loadGeometry().files?.rect).toEqual(rect);
  });

  it("hands focus back immediately and cancels a close or minimize on reactivation", () => {
    const { result } = renderHook(() => useWindowManager(bounds));
    act(() => result.current.open("files"));
    act(() => result.current.open("terminal"));
    act(() => result.current.close("terminal"));
    expect(result.current.top?.id).toBe("files");
    act(() => result.current.open("terminal"));
    act(() => result.current.settle("terminal"));
    expect(result.current.top?.id).toBe("terminal");
    act(() => result.current.minimize("terminal"));
    act(() => result.current.focus("terminal"));
    act(() => vi.advanceTimersByTime(600));
    expect(result.current.top?.id).toBe("terminal");
    expect(result.current.leaving.size).toBe(0);
    expect(ids(result)).toEqual(["files", "terminal"]);
  });

  it("reopens a window where it was left", () => {
    const first = renderHook(() => useWindowManager(bounds));
    act(() => first.result.current.open("files"));
    act(() => first.result.current.move("files", { x: 120, y: 90, w: 720, h: 520 }));
    act(() => void vi.advanceTimersByTime(400));
    first.unmount();
    const second = renderHook(() => useWindowManager(bounds));
    act(() => second.result.current.open("files"));
    expect(second.result.current.state.windows[0]?.rect).toEqual({ x: 120, y: 90, w: 720, h: 520 });
  });

  it("minimizes once the animation ends, or after a fallback delay", () => {
    const { result } = renderHook(() => useWindowManager(bounds));
    act(() => result.current.open("files"));
    act(() => result.current.minimize("files"));
    expect(result.current.state.windows[0]?.minimized).toBe(false);
    act(() => void vi.advanceTimersByTime(600));
    expect(result.current.state.windows[0]?.minimized).toBe(true);
  });

  it("keeps windows reachable when the workspace shrinks", () => {
    const { result, rerender } = renderHook(({ b }) => useWindowManager(b), { initialProps: { b: bounds } });
    act(() => result.current.open("files"));
    act(() => result.current.move("files", { x: 1000, y: 600, w: 400, h: 300 }));
    rerender({ b: { width: 800, height: 600 } });
    const rect = result.current.state.windows[0]?.rect;
    // The title bar stays on screen, so the window can still be dragged back.
    expect(rect?.x).toBeLessThan(800);
    expect(rect?.y).toBeLessThan(600);
    expect(rect?.w).toBeLessThanOrEqual(800);
  });
});
