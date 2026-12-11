import { locale } from "@/i18n";

const clock = new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" });
const day = new Intl.DateTimeFormat(locale, { dateStyle: "long" });
const full = new Intl.DateTimeFormat(locale, { dateStyle: "long", timeStyle: "medium", hourCycle: "h23" });

function timestamp(at: string | undefined): Date | undefined {
  const date = new Date(at ?? "");
  return Number.isFinite(date.getTime()) ? date : undefined;
}

/** The local clock and full timestamp for a log entry. */
export function logTime(at: string | undefined) {
  const date = timestamp(at);
  return date && { clock: clock.format(date), full: full.format(date) };
}

/** The dated heading for an entry's local calendar day. */
export function logDay(at: string | undefined): string | undefined {
  const date = timestamp(at);
  return date && day.format(date);
}

/** ISO 8601 with the browser's UTC offset at the entry's time. */
export function localIso(at: string | undefined): string {
  const date = timestamp(at);
  if (!date) return "";
  const offset = -date.getTimezoneOffset();
  const local = new Date(date.getTime() + offset * 60_000).toISOString().slice(0, -1);
  const hours = String(Math.floor(Math.abs(offset) / 60)).padStart(2, "0");
  const minutes = String(Math.abs(offset) % 60).padStart(2, "0");
  return local + (offset < 0 ? "-" : "+") + hours + ":" + minutes;
}
