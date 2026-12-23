import { expect, it } from "vitest";
import { cloudflareCredentialErrorKey, connectCredential } from "./cloudflareCredentialError";

it.each([
  ["cloudflare_tunnel_permission", "cloudflareConnect.tunnelKeyPermission"],
  ["cloudflare_dns_permission", "cloudflareConnect.dnsKeyPermission"],
  ["cloudflare_token_permission", "cloudflareConnect.keyAccess"],
  ["cloudflare_tunnel_unreadable", "cloudflareConnect.savedTunnelKeyAccess"],
  ["cloudflare_token_refused", "cloudflareConnect.keyRefused"],
  ["cloudflare_no_account", "cloudflareConnect.keyAccountAccess"],
  ["cloudflare_token_missing", "cloudflareConnect.keyMissing"],
])("uses key wording for %s and asks account users to sign in again", (code, key) => {
  expect(cloudflareCredentialErrorKey(code, "apiKey")).toBe(key);
  expect(cloudflareCredentialErrorKey(code, "oauth")).toBe("cloudflareConnect.accountAccess");
  expect(cloudflareCredentialErrorKey(code, "none")).toBeUndefined();
});

it("keeps the regular error for a missing domain, unrelated errors, or a network failure", () => {
  expect(cloudflareCredentialErrorKey("cloudflare_no_active_zone", "apiKey")).toBeUndefined();
  expect(cloudflareCredentialErrorKey("app_addresses_tunnel_in_use", "oauth")).toBeUndefined();
  expect(cloudflareCredentialErrorKey(undefined, "apiKey")).toBeUndefined();
});

it("uses a newly pasted key over a saved sign-in, and keeps the saved credential when omitted", () => {
  expect(connectCredential("example-key", "oauth")).toBe("apiKey");
  expect(connectCredential(undefined, "oauth")).toBe("oauth");
  expect(connectCredential(undefined, "apiKey")).toBe("apiKey");
});
