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

describe("useMissionControl focus and repeats", () => {
  it("ignores auto-repeated shortcut presses", () => {
    const { result } = renderHook(() => useMissionControl());
    press({ key: "F3" });
    press({ key: "F3", repeat: true });
    press({ key: "F3", repeat: true });
    expect(result.current.active).toBe(true);
  });

  it("gives focus back on cancel, or to the picked window", () => {
    const before = document.createElement("button");
    const picked = document.createElement("section");
    picked.tabIndex = -1;
    document.body.append(before, picked);
    before.focus();
    const { result } = renderHook(() => useMissionControl());
    press({ key: "F3" });
    picked.focus();
    press({ key: "Escape" });
    expect(document.activeElement).toBe(before);

    press({ key: "F3" });
    act(() => result.current.pick(picked));
    expect(document.activeElement).toBe(picked);
    before.remove();
    picked.remove();
  });
});
