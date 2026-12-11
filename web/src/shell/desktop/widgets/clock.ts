// Pure helpers of the clock widget: hand angles, a zone's offset from local time and a city's
// name from its time zone.

/** Angles in degrees, clockwise from 12, of the hour, minute and second hands at `hours:minutes:seconds`. */
export function handAngles(hours: number, minutes: number, seconds: number): { hour: number; minute: number; second: number } {
  return {
    hour: ((hours % 12) + minutes / 60) * 30,
    minute: (minutes + seconds / 60) * 6,
    second: seconds * 6,
  };
}

/** Hours, minutes and seconds the wall clock shows in `zone` (or locally) at `date`. */
export function wallTime(date: Date, zone?: string): { hours: number; minutes: number; seconds: number } {
  const parts = new Intl.DateTimeFormat("en-GB", { timeZone: zone, hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23" }).formatToParts(date);
  const part = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? 0);
  return { hours: part("hour"), minutes: part("minute"), seconds: part("second") };
}

/** Minutes `zone` is ahead of UTC at `date` (negative when behind). */
export function zoneOffset(date: Date, zone?: string): number {
  const name = new Intl.DateTimeFormat("en-US", { timeZone: zone, timeZoneName: "longOffset" }).formatToParts(date).find((p) => p.type === "timeZoneName")?.value ?? "GMT";
  const match = /GMT([+-])(\d{2}):?(\d{2})?/.exec(name);
  if (!match) return 0;
  const minutes = Number(match[2]) * 60 + Number(match[3] ?? 0);
  return match[1] === "-" ? -minutes : minutes;
}

/** How far `zone` is from local time, as "+4 h", "−3 h 30" or "" when it is the same. */
export function offsetLabel(date: Date, zone: string, localZone?: string): string {
  const diff = zoneOffset(date, zone) - zoneOffset(date, localZone);
  if (diff === 0) return "";
  const sign = diff > 0 ? "+" : "−";
  const hours = Math.floor(Math.abs(diff) / 60);
  const minutes = Math.abs(diff) % 60;
  return `${sign}${hours} h${minutes ? ` ${String(minutes).padStart(2, "0")}` : ""}`;
}

/** The city of a time zone, as people write it: "America/Sao_Paulo" gives "Sao Paulo". */
export function cityName(zone: string): string {
  return (zone.split("/").pop() ?? zone).replaceAll("_", " ");
}
