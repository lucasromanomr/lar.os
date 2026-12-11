// Which apps the desktop Dock keeps, in which order, on this device. `null` means the
// catalogue's pinned apps; once the user edits the Dock, the list is saved as it is.
import { useSyncExternalStore } from "react";
import { visibleApps } from "@/apps/registry";

const KEY = "lar.desktop.dock";
/** Most apps kept in the Dock; running apps still show beside them. */
export const DOCK_MAX = 16;
const listeners = new Set<() => void>();
let current: string[] | null | undefined;

/** Prefix of an installed (Docker) app's id in the Dock, as on the home screen. */
export const INSTALLED = "installed:";

/**
 * The kept apps: the saved list (system apps that no longer exist dropped), or the pinned ones.
 * Installed apps stay listed: they load later, and the Dock skips one that is gone.
 */
export function keptApps(saved: readonly string[] | null, known: readonly string[], pinned: readonly string[]): string[] {
  return (saved ?? pinned).filter((id) => known.includes(id) || id.startsWith(INSTALLED));
}

export function keep(list: readonly string[], id: string): string[] {
  return list.includes(id) || list.length >= DOCK_MAX ? [...list] : [...list, id];
}

/** `list` with `id` at `index` (moved there if already kept); unchanged when the Dock is full. */
export function keepAt(list: readonly string[], id: string, index: number): string[] {
  if (!list.includes(id) && list.length >= DOCK_MAX) return [...list];
  const next = list.filter((item) => item !== id);
  next.splice(Math.max(0, Math.min(index, next.length)), 0, id);
  return next;
}

export function unkeep(list: readonly string[], id: string): string[] {
  return list.filter((item) => item !== id);
}

/** `list` with the app at `from` moved to `to`. */
export function moveKept(list: readonly string[], from: number, to: number): string[] {
  const next = [...list];
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(Math.max(0, Math.min(to, next.length)), 0, item);
  return next;
}

function read(): string[] | null {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return Array.isArray(raw) ? [...new Set(raw.filter((id): id is string => typeof id === "string" && id.length <= 96))].slice(0, DOCK_MAX) : null;
  } catch {
    return null;
  }
}

export function savedDock(): string[] | null {
  if (current === undefined) current = read();
  return current;
}

/** Saves the Dock's kept apps on this device. `change` gets the list as it shows now. */
export function updateDock(shown: readonly string[], change: (list: readonly string[]) => string[]): void {
  current = change(shown);
  try {
    localStorage.setItem(KEY, JSON.stringify(current));
  } catch {
    // shortcut: storage full or blocked keeps the change for this visit only.
  }
  for (const listener of listeners) listener();
}

export function useSavedDock(): string[] | null {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    savedDock,
    () => null,
  );
}

// Functions, not constants: what the user may open is known only after sign-in.
const KNOWN = () => visibleApps().map((app) => app.id);
const PINNED = () => visibleApps().filter((app) => app.pinned).map((app) => app.id);

/** Puts an app in the Dock at `index` among the kept apps (from a drop or the Add sheet). */
export function putInDock(id: string, index = Infinity): void {
  const kept = keptApps(savedDock(), KNOWN(), PINNED());
  updateDock(kept, (list) => keepAt(list, id, index));
}

/** The apps the Dock keeps now, and a switch for one of them (keep it, or take it out). */
export function useKept(): { kept: string[]; toggle: (id: string) => void } {
  const kept = keptApps(useSavedDock(), KNOWN(), PINNED());
  return { kept, toggle: (id) => updateDock(kept, (list) => (list.includes(id) ? unkeep(list, id) : keep(list, id))) };
}
