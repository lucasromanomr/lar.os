// The interface font, for this device (like Animations): Nunito by default, Inter, or the
// system font. Both web fonts are bundled with the app (SIL OFL 1.1, see CREDITS.md); the
// browser downloads only the character ranges a page uses.
import "@fontsource-variable/nunito/wght.css";
import "@fontsource-variable/inter/wght.css";
import { useSyncExternalStore } from "react";

export const FONTS = ["nunito", "inter", "system"] as const;
export type FontChoice = (typeof FONTS)[number];

const KEY = "lar.font";
const listeners = new Set<() => void>();

export function parseFont(raw: string | null | undefined): FontChoice {
  return FONTS.find((f) => f === raw) ?? "nunito";
}

function read(): FontChoice {
  try {
    return parseFont(globalThis.localStorage?.getItem(KEY));
  } catch {
    return "nunito";
  }
}

let current = read();

/** Writes the attribute the typography tokens read; the default needs none. */
export function applyFont(root: HTMLElement, font: FontChoice): void {
  if (font === "nunito") delete root.dataset.font;
  else root.dataset.font = font;
}

export function currentFont(): FontChoice {
  return current;
}

export function setFont(font: FontChoice): void {
  current = font;
  try {
    if (font === "nunito") globalThis.localStorage?.removeItem(KEY);
    else globalThis.localStorage?.setItem(KEY, font);
  } catch {
    // The choice still applies for this visit.
  }
  applyFont(document.documentElement, font);
  for (const listener of listeners) listener();
}

/** Applies the stored choice before the first paint. */
export function initFont(): void {
  applyFont(document.documentElement, current);
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useFont(): [FontChoice, (font: FontChoice) => void] {
  return [useSyncExternalStore(subscribe, currentFont, currentFont), setFont];
}
