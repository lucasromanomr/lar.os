import { ApiError } from "@/api/client";
import type { MessageKey } from "@/i18n";

const BY_CODE: Partial<Record<string, MessageKey>> = {
  invalid: "settings.error.invalid",
  conflict: "settings.error.conflict",
  forbidden: "settings.error.forbidden",
  not_found: "settings.error.notFound",
  unavailable: "settings.error.unavailable",
  network: "settings.error.network",
};

/** Translation key for a failed call: by the server's stable `code`, never its English text. */
export function errorMessageKey(error: unknown): MessageKey {
  return (error instanceof ApiError && BY_CODE[error.code]) || "settings.error.generic";
}
