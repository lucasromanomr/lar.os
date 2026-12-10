// What the phone/tablet home screen shows and in which order: its widgets (kind, size and the
// details each one shows) and the order of the app icons. Pure functions; homeStore.ts keeps
// the current layout on this device.

/** Widgets the home screen can hold. */
export const WIDGET_KINDS = ["storage", "system", "network", "uptime"] as const;
export type WidgetKind = (typeof WIDGET_KINDS)[number];

/** `small` takes one column, `wide` the whole row. */
export const WIDGET_SIZES = ["small", "wide"] as const;
export type WidgetSize = (typeof WIDGET_SIZES)[number];

/** Details a widget can show or hide; kinds with none only change size. */
export const WIDGET_INFO = {
  storage: [],
  system: ["cpu", "memory", "temperature"],
  network: ["download", "upload", "chart"],
  uptime: [],
} as const satisfies Record<WidgetKind, readonly string[]>;
export type WidgetInfo = (typeof WIDGET_INFO)[WidgetKind][number];

export type HomeWidget = { id: string; kind: WidgetKind; size: WidgetSize; info: WidgetInfo[] };
/** Anything that holds a list of widgets: the home screen layout, the desktop's widgets. */
export type WidgetList = { widgets: HomeWidget[] };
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

/** Most widgets one home screen holds; plenty for a phone and a bound on what is stored. */
export const MAX_WIDGETS = 12;

const defaultSize = (kind: WidgetKind): WidgetSize => (kind === "network" ? "wide" : "small");

export function newWidget(kind: WidgetKind, id: string): HomeWidget {
  return { id, kind, size: defaultSize(kind), info: [...WIDGET_INFO[kind]] };
}

/** First run: storage and system side by side, network across; apps in catalogue order. */
export const DEFAULT_LAYOUT: HomeLayout = {
  widgets: [newWidget("storage", "storage"), newWidget("system", "system"), newWidget("network", "network")],
  apps: [],
  hidden: [],
  dock: null,
  pins: {},
};

const isKind = (value: unknown): value is WidgetKind => WIDGET_KINDS.includes(value as WidgetKind);
const isSize = (value: unknown): value is WidgetSize => WIDGET_SIZES.includes(value as WidgetSize);

function parseWidget(raw: unknown): HomeWidget | null {
  if (typeof raw !== "object" || raw === null) return null;
  const { id, kind, size, info } = raw as Record<string, unknown>;
  if (typeof id !== "string" || id.length === 0 || id.length > 40 || !isKind(kind)) return null;
  const allowed: readonly WidgetInfo[] = WIDGET_INFO[kind];
  const shown = Array.isArray(info) ? info.filter((key): key is WidgetInfo => allowed.includes(key as WidgetInfo)) : [...allowed];
  return { id, kind, size: isSize(size) ? size : defaultSize(kind), info: allowed.length > 0 && shown.length === 0 ? [...WIDGET_INFO[kind]] : shown };
}

/** Stored widgets, cleaned: unknown entries and repeated ids are dropped, at most MAX_WIDGETS kept. */
export function parseWidgets(raw: readonly unknown[]): HomeWidget[] {
  const kept: HomeWidget[] = [];
  for (const widget of raw.map(parseWidget)) {
    if (widget && !kept.some((w) => w.id === widget.id)) kept.push(widget);
  }
  return kept.slice(0, MAX_WIDGETS);
}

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

/** Adds a widget of `kind` at the end, under an id no other widget uses. Full screens stay as they are. */
export function addWidget<L extends WidgetList>(layout: L, kind: WidgetKind): L {
  if (layout.widgets.length >= MAX_WIDGETS) return layout;
  const ids = new Set(layout.widgets.map((w) => w.id));
  let n = 1;
  let id: string = kind;
  while (ids.has(id)) id = `${kind}-${++n}`;
  return { ...layout, widgets: [...layout.widgets, newWidget(kind, id)] };
}

export function removeWidget<L extends WidgetList>(layout: L, id: string): L {
  return { ...layout, widgets: layout.widgets.filter((w) => w.id !== id) };
}

export function resizeWidget<L extends WidgetList>(layout: L, id: string, size: WidgetSize): L {
  return { ...layout, widgets: layout.widgets.map((w) => (w.id === id ? { ...w, size } : w)) };
}

/** Shows or hides one detail; the last detail of a widget cannot be hidden, or it would be empty. */
export function toggleInfo<L extends WidgetList>(layout: L, id: string, key: WidgetInfo): L {
  return {
    ...layout,
    widgets: layout.widgets.map((w) => {
      if (w.id !== id) return w;
      const on = w.info.includes(key);
      if (on && w.info.length === 1) return w;
      const allowed: readonly WidgetInfo[] = WIDGET_INFO[w.kind];
      const info = on ? w.info.filter((k) => k !== key) : allowed.filter((k) => k === key || w.info.includes(k));
      return { ...w, info };
    }),
  };
}
