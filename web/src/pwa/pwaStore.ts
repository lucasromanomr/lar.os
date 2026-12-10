// What the PWA prompts need to know: can the app be installed here, how, and is a new
// version waiting. One small store shared by the install card and the update toast.
import { useSyncExternalStore } from "react";

/** The browser's install offer (Chrome, Edge, Samsung Internet; not Safari). */
export type InstallEvent = Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: "accepted" | "dismissed" }> };

export type PwaState = {
  /** Running as an installed app (standalone window). */
  installed: boolean;
  /** The browser offered an install we can trigger with a button. */
  canPrompt: boolean;
  /** iOS/iPadOS Safari: installing is manual, through Share > Add to Home Screen. */
  manualIos: boolean;
  /** The user said "not now" recently. */
  dismissed: boolean;
  /** A new version of the interface is ready; reloading switches to it. */
  updateReady: boolean;
};

const DISMISS_KEY = "lar.install.dismissedAt";
const DISMISS_DAYS = 30;
const DAY = 86_400_000;

let deferred: InstallEvent | null = null;
let waiting: ServiceWorker | null = null;
let state: PwaState = { installed: false, canPrompt: false, manualIos: false, dismissed: false, updateReady: false };
const listeners = new Set<() => void>();

function set(patch: Partial<PwaState>): void {
  state = { ...state, ...patch };
  for (const listener of listeners) listener();
}

export function dismissedRecently(stored: string | null, now: number): boolean {
  const at = Number(stored);
  return Number.isFinite(at) && at > 0 && now - at < DISMISS_DAYS * DAY;
}

/**
 * Reads where we run. iOS is told apart by `navigator.standalone`, which only iOS Safari
 * defines; that is a feature check, not a user-agent guess.
 */
export function initPwaState(win: Window = window): void {
  const nav = win.navigator as Navigator & { standalone?: boolean };
  const installed = win.matchMedia("(display-mode: standalone)").matches || nav.standalone === true;
  set({
    installed,
    manualIos: !installed && nav.standalone === false,
    dismissed: dismissedRecently(win.localStorage?.getItem(DISMISS_KEY) ?? null, Date.now()),
  });
  win.addEventListener("beforeinstallprompt", (event) => {
    event.preventDefault(); // we show our own card instead of the browser's mini bar
    deferred = event as InstallEvent;
    set({ canPrompt: true });
  });
  win.addEventListener("appinstalled", () => {
    deferred = null;
    set({ installed: true, canPrompt: false });
  });
}

/** Shows the browser's install dialog; false when it was refused or is not available. */
export async function promptInstall(): Promise<boolean> {
  if (!deferred) return false;
  const event = deferred;
  deferred = null;
  set({ canPrompt: false });
  await event.prompt();
  return (await event.userChoice).outcome === "accepted";
}

export function dismissInstall(): void {
  globalThis.localStorage?.setItem(DISMISS_KEY, String(Date.now()));
  set({ dismissed: true });
}

/** Called by the registration when a new worker is installed and waiting. */
export function noteUpdate(worker: ServiceWorker): void {
  waiting = worker;
  set({ updateReady: true });
}

/** Switches to the waiting version; the page reloads once it takes over. */
export function applyUpdate(): void {
  waiting?.postMessage("skipWaiting");
}

export function getPwaState(): PwaState {
  return state;
}

export function usePwaState(): PwaState {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    () => state,
    () => state,
  );
}

/** Whether to show the install card at all. */
export function shouldOfferInstall(s: PwaState): boolean {
  return !s.installed && !s.dismissed && (s.canPrompt || s.manualIos);
}
