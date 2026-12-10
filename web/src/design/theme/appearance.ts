// Appearance preferences (theme and accent) and how they reach the page: two attributes on
// <html> that the colour tokens react to. Kept in localStorage until the settings API stores
// them on the server; `subscribe`/`getAppearance` make it usable with useSyncExternalStore.

export const THEMES = ["auto", "light", "dark"] as const;
export const ACCENTS = ["blue", "purple", "pink", "red", "orange", "yellow", "green", "graphite"] as const;

export type Theme = (typeof THEMES)[number];
export type Accent = (typeof ACCENTS)[number];
export type Appearance = { theme: Theme; accent: Accent };

const STORAGE_KEY = "lar.appearance.v1";
export const DEFAULT_APPEARANCE: Appearance = { theme: "auto", accent: "blue" };

/** Reads a stored value, falling back to the default for anything unknown. */
export function parseAppearance(raw: string | null): Appearance {
  try {
    const value = JSON.parse(raw ?? "{}") as Partial<Record<keyof Appearance, unknown>>;
    return {
      theme: THEMES.find((t) => t === value.theme) ?? DEFAULT_APPEARANCE.theme,
      accent: ACCENTS.find((a) => a === value.accent) ?? DEFAULT_APPEARANCE.accent,
    };
  } catch {
    return DEFAULT_APPEARANCE;
  }
}

/** Writes the attributes the tokens read. "auto" and "blue" remove them (the CSS defaults). */
export function applyAppearance(root: HTMLElement, { theme, accent }: Appearance): void {
  if (theme === "auto") delete root.dataset.theme;
  else root.dataset.theme = theme;
  if (accent === "blue") delete root.dataset.accent;
  else root.dataset.accent = accent;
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

export function subscribeAppearance(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Applies the stored appearance once, before the first render. */
export function initAppearance(): void {
  applyAppearance(document.documentElement, current);
}
