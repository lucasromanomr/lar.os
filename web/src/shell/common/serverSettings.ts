// Server-wide preferences (name, appearance, language, time zone, update channel) kept in one
// store shared by the shell and the Settings app. Loaded once after sign-in; changes are applied
// at once (optimistic), sent one at a time, and rolled back when the server refuses them.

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

// The server's last answer, and the changes sent but not answered yet. What the page shows is
// `confirmed` with the pending changes on top, so an answer to an older change never hides a newer
// one. Writes go one at a time, in the order they were made, so the server ends on the last one.
let confirmed: SettingsDto | null = null;
let pending: Array<{ change: SettingsPatchDto }> = [];
let queue: Promise<unknown> = Promise.resolve();

function publish(next: SettingsDto): void {
  current = next;
  setAppearance(appearanceFromSettings(next));
  document.title = next.name;
  for (const listener of listeners) listener();
}

function show(): void {
  if (confirmed) publish(pending.reduce<SettingsDto>((shown, { change }) => ({ ...shown, ...change }), confirmed));
}

/**
 * Takes settings the server answered from another route (such as a wallpaper upload). Changes
 * still waiting for an answer stay on top of them.
 */
export function publishServerSettings(next: SettingsDto): void {
  confirmed = next;
  show();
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
  loading ??= settingsApi.get().then(
    (settings) => {
      confirmed = settings;
      show();
    },
    (error: unknown) => {
      loading = null;
      throw error;
    },
  );
  return loading;
}

/**
 * Applies `change` right away and sends it after any earlier change. When the server refuses,
 * the change is taken back (newer pending ones stay) and the error is rethrown so the caller can
 * say why.
 */
export async function patchServerSettings(change: SettingsPatchDto): Promise<void> {
  const entry = { change };
  pending.push(entry);
  show();
  const sent = queue.then(() => settingsApi.patch(change));
  queue = sent.catch(() => undefined);
  try {
    confirmed = await sent;
  } finally {
    pending = pending.filter((other) => other !== entry);
    show();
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
  confirmed = null;
  pending = [];
  queue = Promise.resolve();
}
