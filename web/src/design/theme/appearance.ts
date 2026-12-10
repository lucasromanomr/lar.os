// Appearance preferences (theme, accent, reduced transparency, Dock magnification) and how
// they reach the page: attributes on <html> that the tokens and the Dock react to. The settings
// API is the source of truth; localStorage is a cache so the first paint already looks right.
// `subscribe`/`getAppearance` make it usable with useSyncExternalStore.

export const THEMES = ["auto", "light", "dark"] as const;
export const ACCENTS = ["blue", "purple", "pink", "red", "orange", "yellow", "green", "graphite"] as const;

export type Theme = (typeof THEMES)[number];
export type Accent = (typeof ACCENTS)[number];
export type Appearance = {
  theme: Theme;
  accent: Accent;
  /** Solid surfaces instead of glass, on top of the system's own preference. */
  reduceTransparency: boolean;
  /** Dock icons grow under the pointer. */
  dockMagnification: boolean;
};

const STORAGE_KEY = "lar.appearance.v1";
export const DEFAULT_APPEARANCE: Appearance = { theme: "auto", accent: "blue", reduceTransparency: false, dockMagnification: true };

/** Reads a stored value, falling back to the default for anything unknown. */
export function parseAppearance(raw: string | null): Appearance {
  try {
    const value = JSON.parse(raw ?? "{}") as Partial<Record<keyof Appearance, unknown>>;
    return {
      theme: THEMES.find((t) => t === value.theme) ?? DEFAULT_APPEARANCE.theme,
      accent: ACCENTS.find((a) => a === value.accent) ?? DEFAULT_APPEARANCE.accent,
      reduceTransparency: typeof value.reduceTransparency === "boolean" ? value.reduceTransparency : DEFAULT_APPEARANCE.reduceTransparency,
      dockMagnification: typeof value.dockMagnification === "boolean" ? value.dockMagnification : DEFAULT_APPEARANCE.dockMagnification,
    };
  } catch {
    return DEFAULT_APPEARANCE;
  }
}

/** Writes the attributes the tokens read. Default values remove them (the CSS defaults). */
export function applyAppearance(root: HTMLElement, { theme, accent, reduceTransparency, dockMagnification }: Appearance): void {
  if (theme === "auto") delete root.dataset.theme;
  else root.dataset.theme = theme;
  if (accent === "blue") delete root.dataset.accent;
  else root.dataset.accent = accent;
  if (reduceTransparency) root.dataset.transparency = "reduced";
  else delete root.dataset.transparency;
  if (dockMagnification) delete root.dataset.dockMagnification;
  else root.dataset.dockMagnification = "off";
}

/** Storage can be blocked (private mode, policy) and then even reading it throws. */
function readStored(): string | null {
  try {
    return globalThis.localStorage?.getItem(STORAGE_KEY) ?? null;
  } catch {
    return null;
  }
}

/** Saving is best effort: a full or blocked storage must not stop the change. */
function writeStored(value: Appearance): void {
  try {
    globalThis.localStorage?.setItem(STORAGE_KEY, JSON.stringify(value));
  } catch {
    // The preference still applies for this visit.
  }
}

let current: Appearance = parseAppearance(readStored());
const listeners = new Set<() => void>();

export function getAppearance(): Appearance {
  return current;
}

export function setAppearance(change: Partial<Appearance>): void {
  current = { ...current, ...change };
  writeStored(current);
  applyAppearance(document.documentElement, current);
  for (const listener of listeners) listener();
}

let choose: (change: Partial<Appearance>) => void = setAppearance;

/**
 * Sets where a change the user makes goes. The design system only applies it on this device; the
 * app replaces this once, at start, with a function that also stores it (on the server).
 */
export function setAppearanceChooser(handler: (change: Partial<Appearance>) => void): void {
  choose = handler;
}

/** A change made by the user (the setter of `useAppearance`), as opposed to one applied from storage. */
export function chooseAppearance(change: Partial<Appearance>): void {
  choose(change);
}

export function subscribeAppearance(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Applies the stored appearance once, before the first render. */
export function initAppearance(): void {
  applyAppearance(document.documentElement, current);
}
