// Animations on or off, for this device only (like the language): a phone may want them off
// while the desktop keeps them. Off writes `data-motion="off"` on <html>, which
// `base/motion.css` turns into instant transitions. The system's "reduce motion" setting is
// always respected on top of this.
import { useSyncExternalStore } from "react";

const KEY = "lar.motion";
const listeners = new Set<() => void>();

function read(): boolean {
  try {
    return globalThis.localStorage?.getItem(KEY) !== "off";
  } catch {
    return true; // storage blocked: keep the default
  }
}

let enabled = read();

/** Writes the attribute the motion CSS reads. */
export function applyMotion(root: HTMLElement, on: boolean): void {
  if (on) delete root.dataset.motion;
  else root.dataset.motion = "off";
}

export function animationsEnabled(): boolean {
  return enabled;
}

export function setAnimationsEnabled(on: boolean): void {
  enabled = on;
  try {
    if (on) globalThis.localStorage?.removeItem(KEY);
    else globalThis.localStorage?.setItem(KEY, "off");
  } catch {
    // The choice still applies for this visit.
  }
  applyMotion(document.documentElement, on);
  for (const listener of listeners) listener();
}

/** Applies the stored choice before the first paint. */
export function initMotion(): void {
  applyMotion(document.documentElement, enabled);
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The choice and its setter, re-rendering when it changes. */
export function useAnimations(): [boolean, (on: boolean) => void] {
  return [useSyncExternalStore(subscribe, animationsEnabled, animationsEnabled), setAnimationsEnabled];
}
