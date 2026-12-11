import type { UpsReadingDto } from "@/api/generated/UpsReadingDto";
import type { BadgeTone } from "@/design";
import { type MessageKey, t } from "@/i18n";

/** The badge for the UPS's state. */
export function upsBadge(ups: UpsReadingDto): { tone: BadgeTone; label: MessageKey } {
  if (ups.onBattery && ups.lowBattery) return { tone: "danger", label: "settings.energy.ups.low" };
  if (ups.onBattery) return { tone: "warning", label: "settings.energy.ups.onBattery" };
  return { tone: "success", label: "settings.energy.ups.onMains" };
}

/** "1 h 5 min", "12 min" or "40 s". */
export function runtimeText(seconds: number): string {
  if (seconds < 60) return t("settings.energy.ups.seconds", { n: seconds });
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return t("settings.energy.ups.minutes", { n: minutes });
  return t("settings.energy.ups.hours", { h: Math.floor(minutes / 60), m: minutes % 60 });
}

/** The row's second line: charge, time left and load, whatever the UPS reports. */
export function upsSubtitle(ups: UpsReadingDto): string {
  const parts: string[] = [];
  if (ups.charge !== null) parts.push(t("settings.energy.ups.charge", { n: ups.charge }));
  if (ups.runtimeSeconds !== null) parts.push(t("settings.energy.ups.runtime", { time: runtimeText(ups.runtimeSeconds) }));
  if (ups.load !== null) parts.push(t("settings.energy.ups.load", { n: ups.load }));
  return parts.join(" · ");
}

/** Shutdown thresholds the screen offers. */
export const THRESHOLDS = ["10", "20", "30", "40", "50", "60", "70", "80", "90"] as const;
