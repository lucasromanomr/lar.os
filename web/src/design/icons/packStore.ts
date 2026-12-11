// The icon pack in use, as drawn data: null means the bundled Hugeicons. Kept apart from the
// setting itself (theme/iconPack.ts) so every glyph can read it without importing the loaders.
import { useSyncExternalStore } from "react";

/** One generated pack (scripts/icon-packs): SVG bodies on a square grid, keyed by catalog name. */
export type IconPackData = {
  /** Edge of the grid the bodies are drawn on (the viewBox). */
  size: number;
  /** Line icons take the glyph's strokeWidth; filled ones ignore it. */
  stroke: boolean;
  icons: Readonly<Record<string, string>>;
};

let active: IconPackData | null = null;
const listeners = new Set<() => void>();

const current = () => active;
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};

/** Switches every glyph to `data`; null goes back to Hugeicons. */
export function setIconPackData(data: IconPackData | null): void {
  active = data;
  for (const listener of listeners) listener();
}

/** The pack every glyph draws with, re-rendering when it changes. */
export const useIconPackData = (): IconPackData | null => useSyncExternalStore(subscribe, current, current);
