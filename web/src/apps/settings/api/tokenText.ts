import type { ApiTokenDto } from "@/api/generated/ApiTokenDto";
import type { ApiTokenScopeDto } from "@/api/generated/ApiTokenScopeDto";
import type { MessageKey } from "@/i18n";
import { relativeTime, type Text } from "../account/sessionText";

/** Lifetimes offered for a new token, in days; `null` lasts until revoked. */
export const LIFETIMES: ReadonlyArray<number | null> = [7, 30, 90, 365, null];

/** The name of a scope. */
export function scopeKey(scope: ApiTokenScopeDto): MessageKey {
  return scope === "act" ? "settings.api.scope.act" : "settings.api.scope.read";
}

/** The option label of a lifetime: "30 days", "1 year", "Never expires". */
export function lifetimeText(days: number | null): Text {
  if (days === null) return { key: "settings.api.lifetime.never" };
  if (days === 365) return { key: "settings.api.lifetime.year" };
  return { key: "settings.api.lifetime.days", vars: { count: days } };
}

/** How the token's changes are handled, when not the usual way: simulation wins, then asking first. */
export function modeKey(token: Pick<ApiTokenDto, "scope" | "simulate" | "confirmAll" | "skipApproval">): MessageKey | null {
  if (token.scope !== "act") return null;
  if (token.simulate) return "settings.api.mode.simulate";
  if (token.confirmAll) return "settings.api.mode.confirmAll";
  return token.skipApproval ? "settings.api.mode.skipApproval" : null;
}

/** Whether the token no longer works at `now`. */
export function isExpired(token: ApiTokenDto, now: number): boolean {
  return token.expiresAt !== null && Date.parse(token.expiresAt) <= now;
}

/** "Expires in 3 days", "Expired", "Never expires". */
export function expiryText(token: ApiTokenDto, now: number, locale: string): Text {
  if (token.expiresAt === null) return { key: "settings.api.expiry.never" };
  if (isExpired(token, now)) return { key: "settings.api.expiry.expired" };
  const days = Math.max(1, Math.ceil((Date.parse(token.expiresAt) - now) / 86_400_000));
  const when = new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(days, "day");
  return { key: "settings.api.expiry.in", vars: { when } };
}

/** "Used 2 hours ago", "Used just now", "Never used". */
export function lastUseText(token: ApiTokenDto, now: number, locale: string): Text {
  if (token.lastUsedAt === null) return { key: "settings.api.used.never" };
  const when = relativeTime(token.lastUsedAt, now, locale);
  return when ? { key: "settings.api.used.at", vars: { when } } : { key: "settings.api.used.now" };
}

/** An example call with the token, for the person to try in a terminal. */
export function curlExample(origin: string, secret: string): string {
  return `curl -H "Authorization: Bearer ${secret}" ${origin}/api/v1/system/summary`;
}

/** Where MCP clients connect. */
export function mcpUrl(origin: string): string {
  return `${origin}/api/v1/mcp`;
}

/** The Claude Code command that adds LarOS as an MCP server with this token. */
export function mcpCommand(origin: string, secret: string): string {
  return `claude mcp add --transport http laros ${mcpUrl(origin)} --header "Authorization: Bearer ${secret}"`;
}
