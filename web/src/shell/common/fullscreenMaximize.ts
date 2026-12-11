// "Full screen when maximized", for this device only (`lar.fullscreenMaximize`): on a phone or
// tablet in windowed mode, a maximized window covers the whole screen, Dock and clock included,
// like a full-screen app on iPadOS. Off by default.
import { useSyncExternalStore } from "react";

const KEY = "lar.fullscreenMaximize";
const listeners = new Set<() => void>();

function read(): boolean {
  try {
    return globalThis.localStorage?.getItem(KEY) === "on";
  } catch {
    return false; // storage blocked: keep the default
  }
}

let enabled = read();

/** Whether maximizing fills the whole screen on this device. */
export function fullscreenMaximize(): boolean {
  return enabled;
}

/** Turns it on or off on this device. */
export function setFullscreenMaximize(on: boolean): void {
  enabled = on;
  try {
    if (on) globalThis.localStorage?.setItem(KEY, "on");
    else globalThis.localStorage?.removeItem(KEY);
  } catch {
    // The choice still applies for this visit.
  }
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The choice and its setter, re-rendering when it changes. */
export function useFullscreenMaximize(): [boolean, (on: boolean) => void] {
  return [useSyncExternalStore(subscribe, fullscreenMaximize, fullscreenMaximize), setFullscreenMaximize];
}
