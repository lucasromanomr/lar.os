import { ApiError } from "@/api/client";
import type { MessageKey } from "@/i18n";

/** Message key for a failed sign-in or setup. */
export function authErrorKey(error: unknown): MessageKey {
  if (!(error instanceof ApiError)) return "auth.error.generic";
  switch (error.code) {
    case "unauthorized": return "auth.error.invalidCredentials";
    case "rate_limited": return "auth.error.rateLimited";
    case "network": return "auth.error.network";
    case "two_factor_wrong_code": return "auth.error.wrongCode";
    case "two_factor_challenge_expired": return "auth.error.challengeExpired";
    default: return "auth.error.generic";
  }
}
