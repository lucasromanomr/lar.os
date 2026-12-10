// Turns a failed API call into a translation key, by the server's stable `code` (never its
// English text). A broken rule (`app_port_in_use`) has its own key, `errors.appPortInUse`,
// filled with the rule's `params`. Otherwise each screen passes the codes it words itself;
// codes that mean the same thing everywhere, such as trial mode, are covered here once.
import { isMessageKey, t, type MessageKey } from "@/i18n";
import { ApiError } from "./client";

const SHARED: Partial<Record<string, MessageKey>> = {
  trial_mode: "errors.trialMode",
};

/** `app_port_in_use` → `errors.appPortInUse`, when the catalog words that code. */
function ruleKey(code: string): MessageKey | undefined {
  const key = `errors.${code.replace(/_([a-z0-9])/g, (_, c: string) => c.toUpperCase())}`;
  return isMessageKey(key) ? key : undefined;
}

/** The key for `error`: its rule's own key, then the screen's, then the shared one, then `fallback`. */
export function apiErrorKey(error: unknown, byCode: Partial<Record<string, MessageKey>>, fallback: MessageKey): MessageKey {
  if (!(error instanceof ApiError)) return fallback;
  return ruleKey(error.code) ?? byCode[error.code] ?? SHARED[error.code] ?? fallback;
}

/** The translated text for `error`, with the rule's params filled in. */
export function apiErrorText(error: unknown, byCode: Partial<Record<string, MessageKey>>, fallback: MessageKey): string {
  return t(apiErrorKey(error, byCode, fallback), error instanceof ApiError ? error.params : undefined);
}

/**
 * A rule broken outside a failed call (a compose check, a failed job), shaped like the error
 * body, as an `ApiError` so it goes through the same mapping.
 */
export function ruleError(code: string, params: Readonly<Record<string, string>>, message = ""): ApiError {
  return new ApiError(0, code, message, params);
}
