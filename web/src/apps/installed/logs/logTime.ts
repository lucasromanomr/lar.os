import { locale } from "@/i18n";

function timestamp(at: string | undefined): Date | undefined {
  const date = new Date(at ?? "");
  return Number.isFinite(date.getTime()) ? date : undefined;
}

/** Formats a feed's timestamps and calendar days in the browser's time zone. */
export function logDates(language: string) {
  const clock = new Intl.DateTimeFormat(language, { hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" });
  const day = new Intl.DateTimeFormat(language, { dateStyle: "long" });
  const full = new Intl.DateTimeFormat(language, { dateStyle: "long", timeStyle: "medium", hourCycle: "h23" });
  return {
    time: (at: string | undefined) => {
      const date = timestamp(at);
      return date && { clock: clock.format(date), full: full.format(date) };
    },
    day: (at: string | undefined) => {
      const date = timestamp(at);
      return date && day.format(date);
    },
  };
}

/** A feed's formatters for timestamps and day headings. */
export type LogDates = ReturnType<typeof logDates>;

/** The default formats follow the active interface language. */
export const defaultLogDates = logDates(locale);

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
