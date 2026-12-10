// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useMissionControl } from "./useMissionControl";

const press = (init: KeyboardEventInit) => act(() => void window.dispatchEvent(new KeyboardEvent("keydown", init)));

describe("useMissionControl", () => {
  afterEach(() => vi.useRealTimers());

  it("opens with F3 or Ctrl+Up and leaves with Escape, then settles", () => {
    vi.useFakeTimers();
    const { result } = renderHook(() => useMissionControl());
    press({ key: "F3" });
    expect(result.current.phase).toBe("on");
    press({ key: "Escape" });
    expect(result.current.phase).toBe("leaving");
    act(() => void vi.runAllTimers());
    expect(result.current.phase).toBe("off");
    press({ key: "ArrowUp", ctrlKey: true });
    expect(result.current.active).toBe(true);
  });

  it("leaves Ctrl+Alt+Up to the window shortcuts", () => {
    const { result } = renderHook(() => useMissionControl());
    press({ key: "ArrowUp", ctrlKey: true, altKey: true });
    expect(result.current.phase).toBe("off");
  });
});
