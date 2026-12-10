// Maps failed public-share calls to messages; the server's own text is never shown.
import { ApiError } from "@/api/client";
import type { MessageKey } from "@/i18n";

const BY_CODE: Partial<Record<string, MessageKey>> = {
  not_found: "share.public.missing",
  unauthorized: "share.public.wrongPassword",
  rate_limited: "share.public.tooMany",
  network: "share.public.network",
};

/** Translation key for a failed call made by the public share page. */
export function publicErrorKey(error: unknown): MessageKey {
  if (!(error instanceof ApiError)) return "share.public.generic";
  if (error.status === 404) return "share.public.missing";
  return BY_CODE[error.code] ?? "share.public.generic";
}

/** A missing, revoked, expired or used-up link all look the same to a visitor. */
export function isMissing(error: unknown): boolean {
  return error instanceof ApiError && error.status === 404;
}

/**
 * A folder listing failed because the link itself no longer opens: the unlock
 * grant expired (`unauthorized`) or the link was revoked or used up (`not_found`).
 * Retrying the listing cannot help; the page has to open the link again.
 */
export function needsReopen(code: string): boolean {
  return code === "unauthorized" || code === "not_found";
}
