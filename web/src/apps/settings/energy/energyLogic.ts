// Pure formatting and rules of the Energy page: chart labels, kWh, money and what the reading
// leaves out. Everything takes the locale so tests can pin it.

import type { EnergyPointDto } from "@/api/generated/EnergyPointDto";
import type { PowerSourceDto } from "@/api/generated/PowerSourceDto";
import type { EnergyRange } from "@/api/power";
import type { BarDatum } from "@/design";
import type { MessageKey } from "@/i18n";

const AXIS: Record<EnergyRange, Intl.DateTimeFormatOptions> = {
  day: { hour: "numeric" },
  week: { weekday: "short" },
  month: { day: "numeric" },
  year: { month: "short" },
};

const LONG: Record<EnergyRange, Intl.DateTimeFormatOptions> = {
  day: { hour: "2-digit", minute: "2-digit" },
  week: { weekday: "long", day: "numeric", month: "short" },
  month: { weekday: "short", day: "numeric", month: "short" },
  year: { month: "long", year: "numeric" },
};

/**
 * Chart bars of an energy series, labelled in the viewer's language and in the server's calendar:
 * the server cuts days and months at `utcOffsetSeconds`, so a bucket must be named in that same
 * calendar, whatever the browser's own time zone is.
 */
export function energyBars(range: EnergyRange, points: readonly EnergyPointDto[], locale: string, utcOffsetSeconds: number): BarDatum[] {
  // Shift to the server's wall clock and read it as UTC: Intl takes zone names, not plain offsets.
  const axis = new Intl.DateTimeFormat(locale, { ...AXIS[range], timeZone: "UTC" });
  const long = new Intl.DateTimeFormat(locale, { ...LONG[range], timeZone: "UTC" });
  return points.map((p) => {
    const date = new Date(Date.parse(p.start) + utcOffsetSeconds * 1000);
    return { label: axis.format(date), description: long.format(date), value: p.kwh };
  });
}

/** "0.152 kWh" with up to three decimals below 10, one above. */
export function formatKwh(kwh: number, locale: string): string {
  const digits = kwh < 10 ? 3 : 1;
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(kwh)} kWh`;
}

/** "6.4 W". */
export function formatWatts(watts: number, locale: string): string {
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(watts)} W`;
}

/** Money in the given ISO currency; a code the browser does not know falls back to "1.23 XYZ". */
export function formatMoney(amount: number, currency: string, locale: string): string {
  try {
    return new Intl.NumberFormat(locale, { style: "currency", currency }).format(amount);
  } catch {
    return `${new Intl.NumberFormat(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(amount)} ${currency}`;
  }
}

/** Sentence on where the figure comes from and what it leaves out. */
export function sourceNoteKey(source: PowerSourceDto, includesPeripherals: boolean): MessageKey {
  if (source === "estimate") return "settings.energy.source.estimate";
  if (includesPeripherals) return "settings.energy.source.full";
  return source === "piPmic" ? "settings.energy.source.piPmic" : "settings.energy.source.rapl";
}

/** Tariff field: a finite number from 0 to 100 (comma or dot as decimal mark), else `null`. */
export function parseTariff(raw: string): number | null {
  const value = Number(raw.trim().replace(",", "."));
  return raw.trim() !== "" && Number.isFinite(value) && value >= 0 && value <= 100 ? value : null;
}

/** Currency field: three letters, upper-cased, else `null`. */
export function parseCurrency(raw: string): string | null {
  const value = raw.trim().toUpperCase();
  return /^[A-Z]{3}$/.test(value) ? value : null;
}
