// What a widget is, on the home screen and on the desktop alike: its kind, size, look (glass,
// tinted or clear, and its colour), the details it shows and the few settings some kinds have
// (a clock's face and cities, a note's text, the app an app widget follows). Pure functions; the stores keep the lists.
import type { Tone } from "@/design";

/** Widgets the home screen and the desktop can hold. */
export const WIDGET_KINDS = ["storage", "system", "network", "uptime", "clock", "note", "app", "apps", "disks", "updates", "remote", "power", "links", "player", "docker"] as const;
export type WidgetKind = (typeof WIDGET_KINDS)[number];

/** `small` is a square, `wide` two squares side by side, `large` four squares (two by two). */
export const WIDGET_SIZES = ["small", "wide", "large"] as const;
export type WidgetSize = (typeof WIDGET_SIZES)[number];

/** `glass` blurs the wallpaper, `tinted` fills the widget with its colour, `clear` draws only the content. */
export const WIDGET_STYLES = ["glass", "tinted", "clear"] as const;
export type WidgetStyle = (typeof WIDGET_STYLES)[number];

/** Colours a widget can take instead of its kind's own. */
export const WIDGET_TONES = ["blue", "indigo", "purple", "pink", "red", "orange", "yellow", "green", "teal", "graphite"] as const satisfies readonly Tone[];
export type WidgetTone = (typeof WIDGET_TONES)[number];

/** How a clock draws the time. */
export const CLOCK_FACES = ["digital", "analog"] as const;
export type ClockFace = (typeof CLOCK_FACES)[number];

/** Details a widget can show or hide; kinds with none only change size and look. */
export const WIDGET_INFO = {
  storage: [],
  system: ["cpu", "memory", "temperature"],
  network: ["download", "upload", "chart"],
  uptime: [],
  clock: ["date", "seconds", "cities"],
  note: [],
  app: ["cpu", "memory", "network"],
  apps: [],
  disks: [],
  updates: [],
  remote: [],
  power: [],
  links: [],
  player: [],
  docker: [],
} as const satisfies Record<WidgetKind, readonly string[]>;
export type WidgetInfo = (typeof WIDGET_INFO)[WidgetKind][number];

/** Details hidden until the user turns them on. */
const OFF_BY_DEFAULT: readonly WidgetInfo[] = ["seconds"];

/** Most extra cities one clock lists. */
export const MAX_CITIES = 3;
/** Most links one shortcuts widget keeps. */
export const MAX_LINKS = 24;
/** Longest note kept, in characters. */
export const MAX_NOTE = 1000;

/**
 * One widget. `style` and `tone` are left out while they are the default (glass, the kind's own
 * colour); `face` and `cities` belong to clocks, `note` to notes, `app` to app widgets,
 * `links` to shortcut widgets.
 */
export type HomeWidget = {
  id: string;
  kind: WidgetKind;
  size: WidgetSize;
  info: WidgetInfo[];
  style?: WidgetStyle;
  tone?: WidgetTone;
  face?: ClockFace;
  /** IANA time zones of the clock's extra cities, in order. */
  cities?: string[];
  note?: string;
  /** Id of the installed app an `app` widget follows. */
  app?: string;
  /** Ids of the links a `links` widget shows, in order; left out to show every link. */
  links?: number[];
};
/** Anything that holds a list of widgets: the home screen layout, the desktop's widgets. */
export type WidgetList = { widgets: HomeWidget[] };
/** The settings `patchWidget` may change in one go. */
export type WidgetPatch = Partial<Pick<HomeWidget, "style" | "tone" | "face" | "cities" | "note" | "app" | "links">>;

/** Most widgets one home screen holds; plenty for a phone and a bound on what is stored. */
export const MAX_WIDGETS = 12;

const defaultSize = (kind: WidgetKind): WidgetSize => (kind === "network" ? "wide" : "small");
const defaultInfo = (kind: WidgetKind): WidgetInfo[] => WIDGET_INFO[kind].filter((key) => !OFF_BY_DEFAULT.includes(key));

export function newWidget(kind: WidgetKind, id: string): HomeWidget {
  return { id, kind, size: defaultSize(kind), info: defaultInfo(kind) };
}

/** Grid cells a widget takes on the home screen: a small one 2 x 2, a wide one the row, a large one 4 x 4. */
export function homeCells(size: WidgetSize, fullRow: number): { w: number; h: number } {
  if (size === "small") return { w: 2, h: 2 };
  return size === "wide" ? { w: fullRow, h: 2 } : { w: 4, h: 4 };
}

const oneOf = <T extends string>(list: readonly T[], value: unknown): value is T => list.includes(value as T);

/** Whether the browser knows `zone` as a time zone. */
export function isTimeZone(zone: string): boolean {
  try {
    return new Intl.DateTimeFormat("en", { timeZone: zone }).resolvedOptions().timeZone.length > 0;
  } catch {
    return false;
  }
}

function parseCities(raw: unknown): string[] | undefined {
  if (!Array.isArray(raw)) return undefined;
  const zones = raw.filter((zone): zone is string => typeof zone === "string" && zone.length <= 64 && isTimeZone(zone));
  return [...new Set(zones)].slice(0, MAX_CITIES);
}

/** The optional settings of a stored widget that look sane; the rest is dropped. */
function parseExtras(raw: Record<string, unknown>): WidgetPatch {
  const extras: WidgetPatch = {};
  if (oneOf(WIDGET_STYLES, raw.style) && raw.style !== "glass") extras.style = raw.style;
  if (oneOf(WIDGET_TONES, raw.tone)) extras.tone = raw.tone;
  if (raw.kind === "clock" && oneOf(CLOCK_FACES, raw.face)) extras.face = raw.face;
  const cities = raw.kind === "clock" ? parseCities(raw.cities) : undefined;
  if (cities && cities.length > 0) extras.cities = cities;
  if (raw.kind === "note" && typeof raw.note === "string" && raw.note.length > 0) extras.note = raw.note.slice(0, MAX_NOTE);
  if (raw.kind === "app" && typeof raw.app === "string" && raw.app.length > 0 && raw.app.length <= 96) extras.app = raw.app;
  const links = raw.kind === "links" && Array.isArray(raw.links) ? raw.links.filter((id): id is number => Number.isSafeInteger(id) && (id as number) > 0) : [];
  if (links.length > 0) extras.links = [...new Set(links)].slice(0, MAX_LINKS);
  return extras;
}

function parseWidget(raw: unknown): HomeWidget | null {
  if (typeof raw !== "object" || raw === null) return null;
  const fields = raw as Record<string, unknown>;
  const { id, kind, size, info } = fields;
  if (typeof id !== "string" || id.length === 0 || id.length > 40 || !oneOf(WIDGET_KINDS, kind)) return null;
  const allowed: readonly WidgetInfo[] = WIDGET_INFO[kind];
  const shown = Array.isArray(info) ? info.filter((key): key is WidgetInfo => allowed.includes(key as WidgetInfo)) : defaultInfo(kind);
  return {
    id,
    kind,
    size: oneOf(WIDGET_SIZES, size) ? size : defaultSize(kind),
    info: allowed.length > 0 && shown.length === 0 ? defaultInfo(kind) : shown,
    ...parseExtras(fields),
  };
}

/** Stored widgets, cleaned: unknown entries and repeated ids are dropped, at most MAX_WIDGETS kept. */
export function parseWidgets(raw: readonly unknown[]): HomeWidget[] {
  const kept: HomeWidget[] = [];
  for (const widget of raw.map(parseWidget)) {
    if (widget && !kept.some((w) => w.id === widget.id)) kept.push(widget);
  }
  return kept.slice(0, MAX_WIDGETS);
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

const change = <L extends WidgetList>(layout: L, id: string, edit: (widget: HomeWidget) => HomeWidget): L => ({
  ...layout,
  widgets: layout.widgets.map((w) => (w.id === id ? edit(w) : w)),
});

export function resizeWidget<L extends WidgetList>(layout: L, id: string, size: WidgetSize): L {
  return change(layout, id, (w) => ({ ...w, size }));
}

/** Sets a widget's look or its own settings, cleaned like a stored widget (too many cities, a note too long). */
export function patchWidget<L extends WidgetList>(layout: L, id: string, patch: WidgetPatch): L {
  return change(layout, id, (w) => parseWidget({ ...w, ...patch }) ?? w);
}

/** Shows or hides one detail; the last detail of a widget cannot be hidden, or it would be empty. */
export function toggleInfo<L extends WidgetList>(layout: L, id: string, key: WidgetInfo): L {
  return change(layout, id, (w) => {
    const on = w.info.includes(key);
    if (on && w.info.length === 1) return w;
    const allowed: readonly WidgetInfo[] = WIDGET_INFO[w.kind];
    return { ...w, info: on ? w.info.filter((k) => k !== key) : allowed.filter((k) => k === key || w.info.includes(k)) };
  });
}
