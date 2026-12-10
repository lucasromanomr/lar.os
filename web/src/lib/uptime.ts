import { t } from "../i18n";
import { splitDuration } from "./format";

/** Full uptime: "3 d 4 h 12 min", dropping leading zero units. */
export function formatUptime(seconds: number): string {
  const { days, hours, minutes } = splitDuration(seconds);
  const parts = [];
  if (days > 0) parts.push(t("duration.days", { n: days }));
  if (days > 0 || hours > 0) parts.push(t("duration.hours", { n: hours }));
  parts.push(t("duration.minutes", { n: minutes }));
  return parts.join(" ");
}

/** The two largest units only, for tight spaces: "3 d 4 h", "4 h 12 min", "12 min". */
export function formatUptimeShort(seconds: number): string {
  return formatUptime(seconds).split(" ").slice(0, 4).join(" ");
}
