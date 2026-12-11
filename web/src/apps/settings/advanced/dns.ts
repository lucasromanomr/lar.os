import type { DnsProviderDto } from "@/api/generated/DnsProviderDto";
import type { MessageKey } from "@/i18n";

/** The choices in the order the menu shows them. */
export const DNS_PROVIDERS: readonly DnsProviderDto[] = ["router", "cloudflare", "google", "custom"];

/** The menu label of each choice. */
export const DNS_PROVIDER_KEYS: Record<DnsProviderDto, MessageKey> = {
  router: "settings.advanced.dns.router",
  cloudflare: "settings.advanced.dns.cloudflare",
  google: "settings.advanced.dns.google",
  custom: "settings.advanced.dns.custom",
};

/** Splits what the owner typed (commas, spaces or new lines between addresses) into addresses. */
export function parseServerList(text: string): string[] {
  return text.split(/[\s,;]+/).filter((s) => s.length > 0);
}

/** The addresses as the field shows them. */
export function formatServerList(servers: readonly string[]): string {
  return servers.join(", ");
}
