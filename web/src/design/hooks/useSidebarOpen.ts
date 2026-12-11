// Whether each app's sidebar is shown, kept on this device (`lar.sidebar`: ids of the apps whose
// sidebar the person collapsed), so an app opens the way it was left.
import { useCallback, useSyncExternalStore } from "react";

const KEY = "lar.sidebar";
const listeners = new Set<() => void>();

/** Reads the stored list of collapsed ids; anything malformed counts as none. */
export function parseCollapsed(raw: string | null | undefined): readonly string[] {
  try {
    const value: unknown = JSON.parse(raw ?? "[]");
    return Array.isArray(value) ? value.filter((id): id is string => typeof id === "string") : [];
  } catch {
    return [];
  }
}

function read(): readonly string[] {
  try {
    return parseCollapsed(globalThis.localStorage?.getItem(KEY));
  } catch {
    return [];
  }
}

let collapsed = read();

function save(next: readonly string[]): void {
  collapsed = next;
  try {
    if (next.length === 0) globalThis.localStorage?.removeItem(KEY);
    else globalThis.localStorage?.setItem(KEY, JSON.stringify(next));
  } catch {
    // Still applies for this visit.
  }
  for (const listener of listeners) listener();
}

/** Shows (`true`) or collapses (`false`) the sidebar of `id`. */
export function setSidebarOpen(id: string, open: boolean): void {
  const without = collapsed.filter((other) => other !== id);
  save(open ? without : [...without, id]);
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/**
 * Whether the sidebar of `id` (an app id, or `<app>.<part>`) is shown, its setter and a toggle.
 * Every window of the app follows the same choice.
 */
export function useSidebarOpen(id: string): [open: boolean, setOpen: (open: boolean) => void, toggle: () => void] {
  const open = useSyncExternalStore(subscribe, () => !collapsed.includes(id), () => true);
  const setOpen = useCallback((value: boolean) => setSidebarOpen(id, value), [id]);
  const toggle = useCallback(() => setSidebarOpen(id, collapsed.includes(id)), [id]);
  return [open, setOpen, toggle];
}

/** Forgets every choice; for tests. */
export function resetSidebars(): void {
  save([]);
}
