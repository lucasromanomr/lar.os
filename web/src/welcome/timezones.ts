// Time zones the wizard offers: the browser's own IANA list, with the browser's zone first.

/** Every IANA zone the browser knows, or just the given one when it cannot list them. */
export function timezoneList(current: string): string[] {
  const all = typeof Intl.supportedValuesOf === "function" ? Intl.supportedValuesOf("timeZone") : [];
  const list = all.includes(current) ? all : [current, ...all];
  return list.length ? list : ["UTC"];
}

/** The zone this device is in; the server's own zone is usually the same. */
export function deviceTimezone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC";
}

/** "America/Sao_Paulo" → "America / Sao Paulo", for the list. */
export function timezoneLabel(zone: string): string {
  return zone.replaceAll("_", " ").replaceAll("/", " / ");
}
