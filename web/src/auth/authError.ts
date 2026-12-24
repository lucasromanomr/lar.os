import { ApiError } from "@/api/client";
import type { MessageKey } from "@/i18n";

/** Message key for a failed sign-in or setup. */
export function authErrorKey(error: unknown): MessageKey {
  if (!(error instanceof ApiError)) return "auth.error.generic";
  switch (error.code) {
    case "unauthorized": return "auth.error.invalidCredentials";
    case "rate_limited": return "auth.error.rateLimited";
    case "setup_needs_local_network": return "errors.setupNeedsLocalNetwork";
    case "network": return "auth.error.network";
    case "two_factor_wrong_code": return "auth.error.wrongCode";
    case "two_factor_challenge_expired": return "auth.error.challengeExpired";
    case "passkeys_unknown": return "auth.error.passkeyUnknown";
    case "passkeys_need_name": return "errors.passkeysNeedName";
    case "passkeys_need_https": return "errors.passkeysNeedHttps";
    case "passkeys_rejected":
    case "passkeys_expired": return "auth.error.passkeyRejected";
    default: return "auth.error.generic";
  }
}
