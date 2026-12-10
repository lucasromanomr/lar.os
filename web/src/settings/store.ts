// Client-side settings: appearance and desktop preferences. Today they live in localStorage;
// the backend's GET/PATCH /api/v1/settings can replace `localBackend` without touching callers,
// because everything goes through a `SettingsBackend` and every value is sanitised on read.

import { useSyncExternalStore } from "react";

export const THEMES = ["auto", "light", "dark"] as const;
export const ACCENTS = ["blue", "purple", "pink", "red", "orange", "yellow", "green", "graphite"] as const;
export const WALLPAPERS = ["lagoon", "dunes", "aurora"] as const;

export type Theme = (typeof THEMES)[number];
export type Accent = (typeof ACCENTS)[number];
export type Wallpaper = (typeof WALLPAPERS)[number];

export type ClientSettings = {
  theme: Theme;
  accent: Accent;
  wallpaper: Wallpaper;
  reduceTransparency: boolean;
  dockMagnification: boolean;
  /** App ids kept in the Dock, in order. */
  dockApps: string[];
};

export const DEFAULT_SETTINGS: ClientSettings = {
  theme: "auto",
  accent: "blue",
  wallpaper: "lagoon",
  reduceTransparency: false,
  dockMagnification: true,
  dockApps: ["files", "terminal", "monitor", "settings", "store"],
};

/** Where settings are kept. Swap for an API-backed one when the server stores them. */
export type SettingsBackend = {
  load(): Promise<unknown>;
  save(settings: ClientSettings, patch: Partial<ClientSettings>): Promise<void>;
};

function pick<T extends string>(allowed: readonly T[], value: unknown, fallback: T): T {
  return typeof value === "string" && (allowed as readonly string[]).includes(value) ? (value as T) : fallback;
}

/** Turns anything (stored JSON, an API answer) into valid settings, field by field. */
export function sanitize(raw: unknown): ClientSettings {
  const r = raw && typeof raw === "object" ? (raw as Record<string, unknown>) : {};
  const d = DEFAULT_SETTINGS;
  const dockApps = Array.isArray(r.dockApps)
    ? [...new Set(r.dockApps.filter((id): id is string => typeof id === "string" && id.length > 0 && id.length < 64))]
    : d.dockApps;
  return {
    theme: pick(THEMES, r.theme, d.theme),
    accent: pick(ACCENTS, r.accent, d.accent),
    wallpaper: pick(WALLPAPERS, r.wallpaper, d.wallpaper),
    reduceTransparency: typeof r.reduceTransparency === "boolean" ? r.reduceTransparency : d.reduceTransparency,
    dockMagnification: typeof r.dockMagnification === "boolean" ? r.dockMagnification : d.dockMagnification,
    dockApps,
  };
}

const STORAGE_KEY = "lar.settings.v1";

export const localBackend: SettingsBackend = {
  load: async () => {
    try {
      return JSON.parse(globalThis.localStorage?.getItem(STORAGE_KEY) ?? "null") as unknown;
    } catch {
      return null;
    }
  },
  save: async (settings) => {
    globalThis.localStorage?.setItem(STORAGE_KEY, JSON.stringify(settings));
  },
};

export type SettingsStore = {
  get(): ClientSettings;
  subscribe(listener: () => void): () => void;
  update(patch: Partial<ClientSettings>): void;
  /** Reads the backend once; until then (or if it fails) the defaults apply. */
  load(): Promise<void>;
};

/** Optimistic store: updates apply at once and are saved in the background. */
export function createSettingsStore(backend: SettingsBackend): SettingsStore {
  let current = DEFAULT_SETTINGS;
  const listeners = new Set<() => void>();
  const emit = () => listeners.forEach((l) => l());
  return {
    get: () => current,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    update(patch) {
      current = sanitize({ ...current, ...patch });
      emit();
      backend.save(current, patch).catch(() => {});
    },
    async load() {
      try {
        current = sanitize(await backend.load());
      } catch {
        current = DEFAULT_SETTINGS;
      }
      emit();
    },
  };
}

export const settings = createSettingsStore(localBackend);

export function useSettings(): ClientSettings {
  return useSyncExternalStore(settings.subscribe, settings.get);
}

/** The theme actually shown: `auto` follows the system. */
export function resolveTheme(theme: Theme, systemDark: boolean): "light" | "dark" {
  return theme === "auto" ? (systemDark ? "dark" : "light") : theme;
}

/** Mirrors the settings on `<html>` so CSS can follow them. Returns a cleanup function. */
export function bindDocument(store: SettingsStore, root: HTMLElement = document.documentElement): () => void {
  const dark = window.matchMedia("(prefers-color-scheme: dark)");
  const apply = () => {
    const s = store.get();
    const theme = resolveTheme(s.theme, dark.matches);
    root.dataset.theme = theme;
    root.dataset.accent = s.accent;
    root.dataset.wallpaper = s.wallpaper;
    root.dataset.transparency = s.reduceTransparency ? "reduced" : "full";
    root.style.colorScheme = theme;
  };
  apply();
  const unsubscribe = store.subscribe(apply);
  dark.addEventListener("change", apply);
  return () => {
    unsubscribe();
    dark.removeEventListener("change", apply);
  };
}
