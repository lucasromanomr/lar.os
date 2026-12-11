// @vitest-environment happy-dom
import { act, fireEvent, render, renderHook, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setFullscreenMaximize } from "../../common/fullscreenMaximize";
import type { Win } from "../../wm/windows";
import { Grabber } from "./Grabber";
import { useImmersive } from "./useImmersive";

const coarse = vi.hoisted(() => ({ value: true }));
vi.mock("@/design", async (real) => ({ ...(await real<object>()), useMediaQuery: () => coarse.value }));

const win = (patch: Partial<Win> = {}): Win => ({
  id: "files",
  rect: { x: 0, y: 0, w: 800, h: 600 },
  restore: null,
  zone: "maximize",
  minimized: false,
  z: 1,
  min: { w: 300, h: 200 },
  ...patch,
});

afterEach(() => {
  setFullscreenMaximize(false);
  coarse.value = true;
});

describe("full screen when maximized", () => {
  it("covers the screen only for a maximized front window, with the option on, on touch", () => {
    const { result, rerender } = renderHook(({ top, mission }) => useImmersive(top, mission, vi.fn()), {
      initialProps: { top: win() as Win | undefined, mission: false },
    });
    expect(result.current.active).toBe(false);
    act(() => setFullscreenMaximize(true));
    expect(result.current.active).toBe(true);
    rerender({ top: win({ zone: "left" }), mission: false });
    expect(result.current.active).toBe(false);
    rerender({ top: win(), mission: true });
    expect(result.current.active).toBe(false);
    coarse.value = false;
    rerender({ top: win(), mission: false });
    expect(result.current.active).toBe(false);
  });

  it("shows the Dock on demand and forgets it when full screen ends", () => {
    setFullscreenMaximize(true);
    const { result, rerender } = renderHook(({ top }) => useImmersive(top, false, vi.fn()), { initialProps: { top: win() as Win | undefined } });
    act(() => result.current.showDock());
    expect(result.current.dockShown).toBe(true);
    rerender({ top: win({ minimized: true }) });
    expect(result.current.dockShown).toBe(false);
  });

  it("maximizes the app picked from the revealed Dock, but not one reached otherwise", () => {
    setFullscreenMaximize(true);
    const maximize = vi.fn();
    const { result, rerender } = renderHook(({ top }) => useImmersive(top, false, maximize), { initialProps: { top: win() as Win | undefined } });
    act(() => result.current.showDock());
    rerender({ top: win({ id: "store", zone: null }) });
    expect(maximize).toHaveBeenCalledWith("store");
    rerender({ top: win({ id: "store" }) });
    act(() => result.current.hideDock());
    rerender({ top: win({ id: "terminal", zone: null }) });
    expect(maximize).toHaveBeenCalledOnce();
  });

  it("the grabber shows the Dock when tapped", () => {
    const onShow = vi.fn();
    render(<Grabber onShow={onShow} />);
    fireEvent.click(screen.getByRole("button", { name: "Show Dock" }));
    expect(onShow).toHaveBeenCalledOnce();
  });
});
