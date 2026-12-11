// What the phone/tablet home screen shows and in which order: its widgets (see widgetModel.ts),
// the order of the app icons, the Dock and the cells picked by hand. Pure functions; homeStore.ts keeps
// the current layout on this device.

import { type HomeWidget, newWidget, parseWidgets } from "./widgetModel";

// Widgets moved to widgetModel.ts; re-exported so existing imports keep working.
export * from "./widgetModel";

/**
 * `apps` is the saved order of home screen apps, with `PAGE_BREAK` where a page was started by
 * hand; `hidden` are apps removed from the home screen (still in Add); `dock` the Dock's apps in
 * order, or null for the catalogue's pinned apps.
 */
export type HomeLayout = { widgets: HomeWidget[]; apps: string[]; hidden: string[]; dock: string[] | null; pins: Pins };

/** A cell picked by hand for an item (`app:<id>`, `widget:<id>`...): page and top-left cell. */
export type Pin = { page: number; col: number; row: number };
export type Pins = Record<string, Pin>;

/** Marks, in the app order, that the next app starts a new page. */
export const PAGE_BREAK = "|";

/** First run: storage and system side by side, network across; apps in catalogue order. */
export const DEFAULT_LAYOUT: HomeLayout = {
  widgets: [newWidget("storage", "storage"), newWidget("system", "system"), newWidget("network", "network")],
  apps: [],
  hidden: [],
  dock: null,
  pins: {},
};

/** A stored layout, cleaned: unknown entries and repeated ids are dropped; anything unreadable gives the default. */
export function parseLayout(raw: unknown): HomeLayout {
  if (typeof raw !== "object" || raw === null) return DEFAULT_LAYOUT;
  const { widgets, apps, hidden, dock, pins } = raw as Record<string, unknown>;
  if (!Array.isArray(widgets) || !Array.isArray(apps)) return DEFAULT_LAYOUT;
  const strings = (list: unknown[]) => list.filter((id): id is string => typeof id === "string" && id.length <= 96);
  // Page breaks may repeat; app ids may not.
  const seen = new Set<string>();
  const order = strings(apps).filter((id) => id === PAGE_BREAK || (!seen.has(id) && Boolean(seen.add(id))));
  return {
    widgets: parseWidgets(widgets),
    apps: order,
    hidden: Array.isArray(hidden) ? [...new Set(strings(hidden))] : [],
    dock: Array.isArray(dock) ? [...new Set(strings(dock).filter((id) => id !== PAGE_BREAK))] : null,
    pins: parsePins(pins),
  };
}

const cellIndex = (value: unknown, max: number) => Number.isInteger(value) && (value as number) >= 0 && (value as number) < max;

/** Hand-picked cells that look sane; anything else is dropped and placed automatically. */
function parsePins(raw: unknown): Pins {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return {};
  const pins: Pins = {};
  for (const [id, pin] of Object.entries(raw).slice(0, 400)) {
    if (id.length > 120 || typeof pin !== "object" || pin === null) continue;
    const { page, col, row } = pin as Record<string, unknown>;
    if (cellIndex(page, 100) && cellIndex(col, 50) && cellIndex(row, 50)) pins[id] = { page, col, row } as Pin;
  }
  return pins;
}

/** `items` in the saved order; ids the layout does not know yet keep their catalogue order at the end. */
export function ordered<T extends { id: string }>(items: readonly T[], order: readonly string[]): T[] {
  const rank = new Map(order.map((id, index) => [id, index]));
  const known = items.filter((item) => rank.has(item.id)).sort((a, b) => (rank.get(a.id) ?? 0) - (rank.get(b.id) ?? 0));
  return [...known, ...items.filter((item) => !rank.has(item.id))];
}

/** `list` with the entry at `from` moved to `to`. */
export function move<T>(list: readonly T[], from: number, to: number): T[] {
  const next = [...list];
  const [item] = next.splice(from, 1);
  if (item === undefined) return next;
  next.splice(Math.max(0, Math.min(to, next.length)), 0, item);
  return next;
}
