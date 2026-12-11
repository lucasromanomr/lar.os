import { ruleError, apiErrorKey } from "@/api/errorKey";
import type { DdnsDto } from "@/api/generated/DdnsDto";
import type { BadgeTone } from "@/design";
import type { MessageKey } from "@/i18n";

/** Providers in the order the form offers them. */
export const PROVIDERS = ["duckdns", "cloudflare", "custom"] as const;
export type Provider = (typeof PROVIDERS)[number];

/** Narrows the server's provider name, falling back to DuckDNS for anything unknown. */
export function asProvider(value: string): Provider {
  return (PROVIDERS as readonly string[]).includes(value) ? (value as Provider) : "duckdns";
}

/** What the form asks for, per provider: the name field and the secret field. */
export const FIELDS: Record<Provider, { name: MessageKey; secret: MessageKey; hint: MessageKey; placeholder: string }> = {
  duckdns: { name: "settings.remote.ddns.subdomain", secret: "settings.remote.ddns.token", hint: "settings.remote.ddns.duckdnsHint", placeholder: "minhacasa" },
  cloudflare: { name: "settings.remote.ddns.hostname", secret: "settings.remote.ddns.apiToken", hint: "settings.remote.ddns.cloudflareHint", placeholder: "home.example.com" },
  custom: { name: "settings.remote.ddns.shownName", secret: "settings.remote.ddns.link", hint: "settings.remote.ddns.customHint", placeholder: "home.example.net" },
};

/** The badge for the saved setting. */
export function ddnsBadge(ddns: DdnsDto): { tone: BadgeTone; label: MessageKey } {
  if (!ddns.enabled) return { tone: "neutral", label: "settings.remote.ddns.paused" };
  if (ddns.status.error) return { tone: "danger", label: "settings.remote.ddns.failing" };
  if (ddns.status.updatedAt) return { tone: "success", label: "settings.remote.ddns.upToDate" };
  return { tone: "warning", label: "settings.remote.ddns.waiting" };
}

/** The wording of a stored failure code (`ddns_refused`), through the shared error catalog. */
export function failureKey(code: string): MessageKey {
  return apiErrorKey(ruleError(code, {}), {}, "settings.remote.ddns.failed");
}
