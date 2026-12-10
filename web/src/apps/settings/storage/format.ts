import { locale } from "@/i18n";

/** "10 Dec 2026, 14:05" in the UI language. */
export function formatDateTime(iso: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(iso));
}

/** Whole number with the locale's grouping ("18,420" / "18.420"). */
export function formatCount(value: number): string {
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(value);
}
