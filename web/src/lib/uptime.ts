import { t } from "../i18n";
import { splitDuration } from "./format";

export function formatUptime(seconds: number): string {
  const { days, hours, minutes } = splitDuration(seconds);
  const parts = [];
  if (days > 0) parts.push(t("duration.days", { n: days }));
  if (days > 0 || hours > 0) parts.push(t("duration.hours", { n: hours }));
  parts.push(t("duration.minutes", { n: minutes }));
  return parts.join(" ");
}
