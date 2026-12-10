// Server-wide preferences (name, appearance, language, time zone, update channel) kept in one
// store shared by the shell and the Settings app. Loaded once after sign-in; changes are applied
// at once (optimistic) and rolled back when the server refuses them.

import { settingsApi } from "@/api/settings";
import type { SettingsDto } from "@/api/generated/SettingsDto";
import type { SettingsPatchDto } from "@/api/generated/SettingsPatchDto";
import { type Appearance, setAppearance } from "@/design";

/** The appearance part of the server settings, as the design system applies it. */
export function appearanceFromSettings(settings: SettingsDto): Appearance {
  const { theme, accent, reduceTransparency, dockMagnification } = settings;
  return { theme, accent, reduceTransparency, dockMagnification };
}

let current: SettingsDto | null = null;
let loading: Promise<void> | null = null;
const listeners = new Set<() => void>();

function publish(next: SettingsDto): void {
  current = next;
  setAppearance(appearanceFromSettings(next));
  document.title = next.name;
  for (const listener of listeners) listener();
}

/** Takes settings the server answered from another route (such as a wallpaper upload). */
export function publishServerSettings(next: SettingsDto): void {
  publish(next);
}

/** The last known settings, `null` until the first load answers. */
export function getServerSettings(): SettingsDto | null {
  return current;
}

/** Re-render hook for useSyncExternalStore. */
export function subscribeServerSettings(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Fetches the settings once per page; later calls share the first request. A failure allows a retry. */
export function loadServerSettings(): Promise<void> {
  loading ??= settingsApi.get().then(publish, (error: unknown) => {
    loading = null;
    throw error;
  });
  return loading;
}

/**
 * Applies `change` right away and sends it. When the server refuses, the previous values come
 * back and the error is rethrown so the caller can say why.
 */
export async function patchServerSettings(change: SettingsPatchDto): Promise<void> {
  const previous = current;
  if (previous) publish({ ...previous, ...change });
  try {
    publish(await settingsApi.patch(change));
  } catch (error) {
    if (previous) publish(previous);
    throw error;
  }
}

/**
 * Applies an appearance change on this device at once and stores it on the server, so every
 * device follows. A refused change is rolled back by `patchServerSettings`.
 */
export function changeAppearance(change: Partial<Appearance>): void {
  setAppearance(change);
  patchServerSettings(change).catch(() => {
    // Rolled back already; the controls show the restored value.
  });
}

/** Test seam: forget what was loaded. */
export function resetServerSettings(): void {
  current = null;
  loading = null;
}
