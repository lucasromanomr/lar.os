import type { CloudflareCredentialDto } from "@/api/generated/CloudflareCredentialDto";
import type { MessageKey } from "@/i18n";

const KEY_ERRORS: Partial<Record<string, MessageKey>> = {
  cloudflare_dns_permission: "cloudflareConnect.dnsKeyPermission",
  cloudflare_tunnel_permission: "cloudflareConnect.tunnelKeyPermission",
  cloudflare_token_permission: "cloudflareConnect.keyAccess",
  cloudflare_tunnel_unreadable: "cloudflareConnect.savedTunnelKeyAccess",
  cloudflare_token_refused: "cloudflareConnect.keyRefused",
  cloudflare_no_account: "cloudflareConnect.keyAccountAccess",
  cloudflare_token_missing: "cloudflareConnect.keyMissing",
};

/** Picks a recovery message for the credential used by the request. */
export function cloudflareCredentialErrorKey(code: string | undefined, credential: CloudflareCredentialDto): MessageKey | undefined {
  if (credential === "oauth" && (code === "cloudflare_oauth_refused" || code === "cloudflare_oauth_missing_scope")) {
    return "cloudflareConnect.accountAccess";
  }
  if (!code || !Object.hasOwn(KEY_ERRORS, code)) return undefined;
  if (credential === "apiKey") return KEY_ERRORS[code];
  if (credential === "oauth") return "cloudflareConnect.accountAccess";
  return undefined;
}

/** A newly pasted key overrides the credential saved before this request. */
export function connectCredential(apiToken: string | undefined, saved: CloudflareCredentialDto): CloudflareCredentialDto {
  return apiToken ? "apiKey" : saved;
}
