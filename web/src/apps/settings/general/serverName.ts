import type { MessageKey } from "@/i18n";

/** Longest server name the settings API accepts, after trimming. */
export const SERVER_NAME_MAX = 63;

export type NameCheck = { ok: true; value: string } | { ok: false; error: MessageKey };

/** Same rule as the server: 1 to 63 characters once trimmed, no control characters. */
export function checkServerName(raw: string): NameCheck {
  const value = raw.trim();
  if (value.length === 0) return { ok: false, error: "settings.general.name.empty" };
  if ([...value].length > SERVER_NAME_MAX) return { ok: false, error: "settings.general.name.tooLong" };
  // oxlint-disable-next-line no-control-regex -- the rule is precisely about control characters
  if (/[\u0000-\u001f\u007f-\u009f]/.test(value)) return { ok: false, error: "settings.general.name.invalid" };
  return { ok: true, value };
}
