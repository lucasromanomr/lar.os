import type { CloudflareOAuthFinishBody } from "@/api/generated/CloudflareOAuthFinishBody";

/** Reads the query-string format shown by the Cloudflare callback page. */
export function parseConnectionResponse(text: string): CloudflareOAuthFinishBody | null {
  const params = new URLSearchParams(text.trim());
  const fields = ["state", "code", "error", "iss"] as const;
  if (fields.some((name) => params.getAll(name).length > 1)) return null;

  const state = params.get("state");
  const code = params.get("code");
  const error = params.get("error");
  const iss = params.get("iss");
  if (!state || (!code && !error) || (params.has("code") && params.has("error"))) return null;
  return { state, ...(code && { code }), ...(error && { error }), ...(iss && { iss }) };
}

/** Accepts only an absolute HTTPS destination without embedded credentials. */
export function signInUrl(value: string): URL | null {
  try {
    const url = new URL(value);
    return url.protocol === "https:" && !url.username && !url.password ? url : null;
  } catch {
    return null;
  }
}
