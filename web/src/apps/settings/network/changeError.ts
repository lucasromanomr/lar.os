import { apiErrorKey } from "@/api/errorKey";
import type { MessageKey } from "@/i18n";

const BY_CODE: Partial<Record<string, MessageKey>> = {
  invalid: "settings.network.error.invalid",
  conflict: "settings.network.error.conflict",
  unavailable: "settings.network.error.unavailable",
  not_found: "settings.network.error.notFound",
};

/** Translation key for a failed network change, from the API error `code` (trial mode included). */
export function changeErrorKey(error: unknown): MessageKey {
  return apiErrorKey(error, BY_CODE, "settings.network.error.generic");
}
