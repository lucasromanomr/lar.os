import type { SessionDto } from "@/api/generated/SessionDto";
import type { MessageKey, Vars } from "@/i18n";
import { describeAgent } from "./userAgent";

/** A translation key with its values. */
export type Text = { key: MessageKey; vars?: Vars };

const UNITS: ReadonlyArray<[Intl.RelativeTimeFormatUnit, number]> = [
  ["day", 86_400_000],
  ["hour", 3_600_000],
  ["minute", 60_000],
];

/** "5 minutes ago" / "há 5 minutos"; under a minute reads as `null` (the caller says "now"). */
export function relativeTime(iso: string, now: number, locale: string): string | null {
  const elapsed = Math.max(0, now - Date.parse(iso));
  const unit = UNITS.find(([, ms]) => elapsed >= ms);
  if (!unit) return null;
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(-Math.floor(elapsed / unit[1]), unit[0]);
}

/** Row title: "Safari on iPhone", or just the part that is known. */
export function sessionTitle(session: SessionDto): Text {
  const { browser, os } = describeAgent(session.userAgent);
  if (browser && os) return { key: "settings.account.sessions.browserOn", vars: { browser, os } };
  if (browser || os) return { key: "settings.account.sessions.only", vars: { name: browser ?? os ?? "" } };
  return { key: "settings.account.sessions.unknown" };
}

/** Row subtitle: "This device", or when it was last used, plus the address. */
export function sessionSubtitle(session: SessionDto, now: number, locale: string): Text {
  if (session.current) return { key: "settings.account.sessions.thisDevice", vars: { ip: session.ip ?? "" } };
  const when = relativeTime(session.lastSeenAt, now, locale);
  const ip = session.ip ?? "—";
  return when ? { key: "settings.account.sessions.lastSeen", vars: { when, ip } } : { key: "settings.account.sessions.activeNow", vars: { ip } };
}
