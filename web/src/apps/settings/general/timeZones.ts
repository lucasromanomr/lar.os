import type { SelectOption } from "@/design";

/** Time zones the browser knows; empty where `Intl.supportedValuesOf` is missing. */
export function browserTimeZones(): string[] {
  try {
    return Intl.supportedValuesOf("timeZone");
  } catch {
    return [];
  }
}

/**
 * Options of the time zone picker: the known zones plus `UTC` and the current value (which the
 * browser may not list), without repeats, sorted, shown as "America/Sao Paulo".
 */
export function timeZoneOptions(current: string, known: readonly string[]): SelectOption<string>[] {
  const names = [...new Set([...known, "UTC", current])].sort((a, b) => a.localeCompare(b));
  return names.map((value) => ({ value, label: value.replaceAll("_", " ") }));
}
