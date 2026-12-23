export const CLOUDFLARE_KEYS = "https://dash.cloudflare.com/?to=/:account/api-tokens";

const ACCOUNT_KEY_PERMISSIONS = [
  { name: "Cloudflare Tunnel Write", key: "c07321b023e944ff818fec44d8203567", type: "edit" },
  { name: "DNS Write", key: "4755a26eedb94da69e1066d98aa820be", type: "edit" },
  { name: "Zone Read", key: "c8fed203ed3043cba015a93ad1616f1f", type: "read" },
  { name: "Account Settings Read", key: "c1fde68c7bcc44588cbb6ddbc16d6480", type: "read" },
] as const;

/** Builds the Cloudflare account key template with the dashboard's literal account placeholder. */
export function cloudflareKeyTemplate(): string {
  const permissions = ACCOUNT_KEY_PERMISSIONS.map(({ key, type }) => ({ key, type }));
  return `${CLOUDFLARE_KEYS}&permissionGroupKeys=${encodeURIComponent(JSON.stringify(permissions))}&name=LarOS`;
}
