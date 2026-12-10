// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { desktopApi } from "@/api/desktop";
import { loadLayout, resetLayout, setPart, useLayout } from "./layoutStore";

beforeEach(() => resetLayout());
afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("layoutStore", () => {
  it("loads the saved layout once and shares it", async () => {
    const layout = vi.spyOn(desktopApi, "layout").mockResolvedValue({ items: [{ id: "app:files", x: 10, y: 20 }] });
    const { result } = renderHook(() => useLayout());
    expect(result.current).toBeNull();
    await act(() => loadLayout());
    expect(result.current?.get("app:files")).toEqual({ x: 10, y: 20 });
    await loadLayout();
    expect(layout).toHaveBeenCalledOnce();
  });

  it("treats a failed load as an empty layout", async () => {
    vi.spyOn(desktopApi, "layout").mockRejectedValue(new Error("offline"));
    const { result } = renderHook(() => useLayout());
    await act(() => loadLayout());
    expect(result.current?.size).toBe(0);
  });

  it("replaces only its own part, rounds and clamps, then saves the whole layout once", async () => {
    vi.useFakeTimers();
    vi.spyOn(desktopApi, "layout").mockResolvedValue({
      items: [
        { id: "app:files", x: 0, y: 0 },
        { id: "app:old", x: 1, y: 1 },
        { id: "widget:clock", x: 5, y: 5 },
      ],
    });
    const save = vi.spyOn(desktopApi, "saveLayout").mockResolvedValue({ items: [] });
    await loadLayout();
    setPart("app:", [["app:files", { x: 3.6, y: -8 }]]);
    setPart("app:", [["app:files", { x: 4.4, y: 2 }]]);
    expect(save).not.toHaveBeenCalled();
    vi.advanceTimersByTime(300);
    expect(save).toHaveBeenCalledOnce();
    expect(save.mock.calls[0]?.[0].items).toEqual([
      { id: "widget:clock", x: 5, y: 5 },
      { id: "app:files", x: 4, y: 2 },
    ]);
  });

  it("keeps the new spots when saving fails", async () => {
    vi.useFakeTimers();
    vi.spyOn(desktopApi, "layout").mockResolvedValue({ items: [] });
    vi.spyOn(desktopApi, "saveLayout").mockRejectedValue(new Error("offline"));
    const { result } = renderHook(() => useLayout());
    await act(() => loadLayout());
    act(() => setPart("widget:", [["widget:a", { x: 1, y: 2 }]]));
    await act(async () => void vi.advanceTimersByTime(300));
    expect(result.current?.get("widget:a")).toEqual({ x: 1, y: 2 });
  });
});
