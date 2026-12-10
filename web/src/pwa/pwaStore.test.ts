// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import { applyUpdate, dismissInstall, getPwaState, initPwaState, noteUpdate, promptInstall } from "./pwaStore";

/** A window that runs in a tab or standalone, with iOS's `navigator.standalone` when given. */
function fakeWindow(standaloneMedia: boolean, iosStandalone?: boolean) {
  const target = new EventTarget();
  return Object.assign(target, {
    navigator: iosStandalone === undefined ? {} : { standalone: iosStandalone },
    matchMedia: () => ({ matches: standaloneMedia }),
    localStorage,
  }) as unknown as Window;
}

function installEvent(outcome: "accepted" | "dismissed") {
  const event = new Event("beforeinstallprompt", { cancelable: true });
  return Object.assign(event, { prompt: vi.fn(async () => {}), userChoice: Promise.resolve({ outcome }) });
}

describe("pwaStore", () => {
  it("knows an installed app, and iOS Safari that installs by hand", () => {
    initPwaState(fakeWindow(true));
    expect(getPwaState()).toMatchObject({ installed: true, manualIos: false });
    initPwaState(fakeWindow(false, true));
    expect(getPwaState()).toMatchObject({ installed: true, manualIos: false });
    initPwaState(fakeWindow(false, false));
    expect(getPwaState()).toMatchObject({ installed: false, manualIos: true });
  });

  it("keeps the browser's install offer for its own button, usable once", async () => {
    const win = fakeWindow(false);
    initPwaState(win);
    expect(await promptInstall()).toBe(false);
    const offer = installEvent("accepted");
    win.dispatchEvent(offer);
    expect(offer.defaultPrevented).toBe(true);
    expect(getPwaState().canPrompt).toBe(true);
    expect(await promptInstall()).toBe(true);
    expect(offer.prompt).toHaveBeenCalledOnce();
    expect(getPwaState().canPrompt).toBe(false);
    expect(await promptInstall()).toBe(false);
  });

  it("reports a refused install and notices one made from the browser menu", async () => {
    const win = fakeWindow(false);
    initPwaState(win);
    win.dispatchEvent(installEvent("dismissed"));
    expect(await promptInstall()).toBe(false);
    win.dispatchEvent(installEvent("accepted"));
    win.dispatchEvent(new Event("appinstalled"));
    expect(getPwaState()).toMatchObject({ installed: true, canPrompt: false });
    expect(await promptInstall()).toBe(false);
  });

  it("remembers 'not now' across visits", () => {
    dismissInstall();
    expect(getPwaState().dismissed).toBe(true);
    initPwaState(fakeWindow(false));
    expect(getPwaState().dismissed).toBe(true);
    localStorage.clear();
  });

  it("switches to a waiting version only when asked", () => {
    const worker = { postMessage: vi.fn() } as unknown as ServiceWorker;
    noteUpdate(worker);
    expect(getPwaState().updateReady).toBe(true);
    expect(worker.postMessage).not.toHaveBeenCalled();
    applyUpdate();
    expect(worker.postMessage).toHaveBeenCalledWith("skipWaiting");
  });
});
