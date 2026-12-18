// Every placed thing on the desktop (app icons, widgets) shares one saved layout on the
// server (`/api/v1/desktop/layout`). A move keeps the other positions; a save sends the whole layout.
import { useSyncExternalStore } from "react";
import { desktopApi } from "@/api/desktop";

export type Point = { x: number; y: number };
export type Layout = ReadonlyMap<string, Point>;

let layout: Layout | null = null;
let loading: Promise<void> | null = null;
let saveTimer: ReturnType<typeof setTimeout> | undefined;
const listeners = new Set<() => void>();
/** Saves wait this long so a burst of changes is one request. */
const SAVE_DELAY = 300;

function publish(next: Layout): void {
  layout = next;
  for (const listener of listeners) listener();
}

/** Loads the saved layout once per page; an error counts as an empty layout. */
export function loadLayout(): Promise<void> {
  loading ??= desktopApi.layout().then(
    (dto) => publish(new Map(dto.items.map((item) => [item.id, { x: item.x, y: item.y }]))),
    () => publish(new Map()),
  );
  return loading;
}

/**
 * Saves the moved item. Positions of other active items keep their original coordinates,
 * including those that do not fit this screen. Removed items of this kind can be discarded.
 */
export function moveItem(id: string, point: Point, activeIds: readonly string[]): void {
  const prefix = id.slice(0, id.indexOf(":") + 1);
  const active = new Set(activeIds);
  const next = new Map([...(layout ?? [])].filter(([key]) => !key.startsWith(prefix) || active.has(key)));
  next.set(id, { x: Math.round(Math.max(0, point.x)), y: Math.round(Math.max(0, point.y)) });
  publish(next);
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    const items = [...next].map(([itemId, p]) => ({ id: itemId, x: p.x, y: p.y }));
    // shortcut: a failed save keeps the new spots for this session only; the next change retries.
    desktopApi.saveLayout({ items }).catch(() => undefined);
  }, SAVE_DELAY);
}

/** The saved layout, or null while it loads. */
export function useLayout(): Layout | null {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      void loadLayout();
      return () => {
        listeners.delete(listener);
      };
    },
    () => layout,
    () => layout,
  );
}

/** Test helper: forget everything. */
export function resetLayout(): void {
  layout = null;
  loading = null;
  clearTimeout(saveTimer);
}
