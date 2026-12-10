// Turns a failed API call into a translation key, by the server's stable `code` (never its
// English text). Each screen passes the codes it words itself; codes that mean the same thing
// everywhere, such as trial mode, are covered here once.
import type { MessageKey } from "@/i18n";
import { ApiError } from "./client";

const SHARED: Partial<Record<string, MessageKey>> = {
  trial_mode: "errors.trialMode",
};

export function apiErrorKey(error: unknown, byCode: Partial<Record<string, MessageKey>>, fallback: MessageKey): MessageKey {
  if (!(error instanceof ApiError)) return fallback;
  return byCode[error.code] ?? SHARED[error.code] ?? fallback;
}
