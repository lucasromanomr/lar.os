import type { MessageKey } from "@/i18n";

/** Translation key for a failed network change, from the API error `code`. */
export function changeErrorKey(error: unknown): MessageKey {
  const code = error && typeof error === "object" && "code" in error ? error.code : undefined;
  switch (code) {
    case "invalid":
      return "settings.network.error.invalid";
    case "conflict":
      return "settings.network.error.conflict";
    case "unavailable":
      return "settings.network.error.unavailable";
    case "not_found":
      return "settings.network.error.notFound";
    default:
      return "settings.network.error.generic";
  }
}
