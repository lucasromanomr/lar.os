import { apiErrorKey } from "@/api/errorKey";
import type { MessageKey } from "@/i18n";

const BY_CODE: Partial<Record<string, MessageKey>> = {
  app_group_invalid: "groups.invalid",
  app_group_changed: "groups.changed",
  app_group_exists: "groups.exists",
  invalid: "settings.error.invalid",
  conflict: "settings.error.conflict",
  forbidden: "settings.error.forbidden",
  not_found: "settings.error.notFound",
  unavailable: "settings.error.unavailable",
  network: "settings.error.network",
};

/** Translation key for a failed call: by the server's stable `code`, never its English text. */
export function errorMessageKey(error: unknown): MessageKey {
  return apiErrorKey(error, BY_CODE, "settings.error.generic");
}
