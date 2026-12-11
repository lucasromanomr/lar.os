// The settings only some widget kinds have (a clock's face and cities, a note's text, the app,
// links or place a widget follows) and how stored values of them are cleaned.

/** How a clock draws the time. */
export const CLOCK_FACES = ["digital", "analog"] as const;
export type ClockFace = (typeof CLOCK_FACES)[number];

/** Most extra cities one clock lists. */
export const MAX_CITIES = 3;
/** Most links one shortcuts widget keeps. */
export const MAX_LINKS = 24;
/** Longest note kept, in characters. */
export const MAX_NOTE = 1000;

/** A city picked for a weather widget, with the name to show. */
export type WeatherPlace = { name: string; latitude: number; longitude: number };

/** The kind settings a widget may carry. */
export type KindSettings = { face?: ClockFace; cities?: string[]; note?: string; app?: string; links?: number[]; place?: WeatherPlace };

/** Whether the browser knows `zone` as a time zone. */
export function isTimeZone(zone: string): boolean {
  try {
    return new Intl.DateTimeFormat("en", { timeZone: zone }).resolvedOptions().timeZone.length > 0;
  } catch {
    return false;
  }
}

function parseCities(raw: unknown): string[] {
  if (!Array.isArray(raw)) return [];
  const zones = raw.filter((zone): zone is string => typeof zone === "string" && zone.length <= 64 && isTimeZone(zone));
  return [...new Set(zones)].slice(0, MAX_CITIES);
}

function parseLinks(raw: unknown): number[] {
  if (!Array.isArray(raw)) return [];
  return [...new Set(raw.filter((id): id is number => Number.isSafeInteger(id) && (id as number) > 0))].slice(0, MAX_LINKS);
}

function parsePlace(raw: unknown): WeatherPlace | null {
  if (typeof raw !== "object" || raw === null) return null;
  const { name, latitude, longitude } = raw as Record<string, unknown>;
  const inRange = (v: unknown, max: number): v is number => typeof v === "number" && Number.isFinite(v) && Math.abs(v) <= max;
  if (typeof name !== "string" || name.length === 0 || name.length > 80 || !inRange(latitude, 90) || !inRange(longitude, 180)) return null;
  return { name, latitude, longitude };
}

/** The settings of the widget's own kind that look sane; those of other kinds are dropped. */
export function parseKindSettings(raw: Record<string, unknown>): KindSettings {
  const out: KindSettings = {};
  switch (raw.kind) {
    case "clock": {
      if (CLOCK_FACES.includes(raw.face as ClockFace)) out.face = raw.face as ClockFace;
      const cities = parseCities(raw.cities);
      if (cities.length > 0) out.cities = cities;
      break;
    }
    case "note":
      if (typeof raw.note === "string" && raw.note.length > 0) out.note = raw.note.slice(0, MAX_NOTE);
      break;
    case "app":
      if (typeof raw.app === "string" && raw.app.length > 0 && raw.app.length <= 96) out.app = raw.app;
      break;
    case "links": {
      const links = parseLinks(raw.links);
      if (links.length > 0) out.links = links;
      break;
    }
    case "weather": {
      const place = parsePlace(raw.place);
      if (place) out.place = place;
      break;
    }
  }
  return out;
}
