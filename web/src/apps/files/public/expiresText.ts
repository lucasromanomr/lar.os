import { locale, t } from "@/i18n";

const dates = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" });

/** "Available until <date>" for a link with an expiry; empty for a date it cannot read. */
export function expiresText(iso: string): string {
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? "" : t("share.public.until", { date: dates.format(date) });
}
