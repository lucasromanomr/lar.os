import { afterEach, describe, expect, it, vi } from "vitest";
import { noteOpening, recoverFromStaleBuild, reloadOnStaleBuild } from "./staleBuild";

/** Just enough of `window` for the reload: session storage, location and events. */
function fakeWindow(stored: Record<string, string> = {}, storageThrows = false) {
  const listeners = new Map<string, (event: Event) => void>();
  const win = {
    sessionStorage: {
      getItem: (key: string) => {
        if (storageThrows) throw new DOMException("blocked", "SecurityError");
        return stored[key] ?? null;
      },
      setItem: (key: string, value: string) => void (stored[key] = value),
    },
    location: { reload: vi.fn(), replace: vi.fn() },
    addEventListener: (type: string, listener: (event: Event) => void) => listeners.set(type, listener),
  };
  return { win: win as unknown as Window & typeof win, listeners, stored };
}

const chunkError = new TypeError("Failed to fetch dynamically imported module: /assets/Files-abc.js");

afterEach(() => vi.useRealTimers());

describe("stale build recovery", () => {
  it("reloads once for a missing code file and remembers when", () => {
    vi.useFakeTimers({ now: 1_000_000 });
    const { win, stored } = fakeWindow();
    recoverFromStaleBuild(chunkError, win);
    expect(win.location.reload).toHaveBeenCalledOnce();
    expect(stored["lar.staleReloadAt"]).toBe("1000000");
    recoverFromStaleBuild(chunkError, win);
    expect(win.location.reload).toHaveBeenCalledOnce();
  });

  it("leaves other render errors alone", () => {
    const { win } = fakeWindow();
    recoverFromStaleBuild(new Error("Cannot read properties of undefined"), win);
    expect(win.location.reload).not.toHaveBeenCalled();
  });

  it("never loops when session storage is blocked", () => {
    const { win } = fakeWindow({}, true);
    recoverFromStaleBuild(chunkError, win);
    expect(win.location.reload).not.toHaveBeenCalled();
  });

  it("reopens the app that was starting", () => {
    vi.useFakeTimers({ now: 5_000_000 });
    const { win } = fakeWindow();
    noteOpening("files & co");
    recoverFromStaleBuild(chunkError, win);
    expect(win.location.replace).toHaveBeenCalledWith("/?open=files%20%26%20co");
  });

  it("answers Vite's preload error, and lets it through when it will not reload", () => {
    vi.useFakeTimers({ now: 9_000_000 });
    const { win, listeners } = fakeWindow({ "lar.staleReloadAt": String(9_000_000 - 1000) });
    reloadOnStaleBuild(win);
    const event = new Event("vite:preloadError", { cancelable: true });
    listeners.get("vite:preloadError")?.(event);
    expect(event.defaultPrevented).toBe(false);
    vi.setSystemTime(9_000_000 + 60_000);
    const later = new Event("vite:preloadError", { cancelable: true });
    listeners.get("vite:preloadError")?.(later);
    expect(later.defaultPrevented).toBe(true);
  });
});
