// The variables of the install dialog: start from the catalog's values, let the user edit them, and send
// back only what changed, one entry per service, as the install request wants it.
import type { EnvOverrideDto, PlannedEnvDto } from "@/api/appJobs";

/** Row index (as text) → the value in its field. */
export type EnvChoices = Record<string, string>;

/** Every field starts with the catalog's value. */
export function initialEnv(rows: readonly PlannedEnvDto[]): EnvChoices {
  return Object.fromEntries(rows.map((row, i) => [String(i), row.value]));
}

/** The rows the user should look at first (missing or generated), then the rest, as row indexes. */
export function splitRows(rows: readonly PlannedEnvDto[]): { needed: number[]; others: number[] } {
  const indexes = rows.map((_, i) => i);
  return {
    needed: indexes.filter((i) => rows[i]?.need !== "set"),
    others: indexes.filter((i) => rows[i]?.need === "set"),
  };
}

/** Whether a missing variable is still empty. */
export function isStillMissing(row: PlannedEnvDto, value: string | undefined): boolean {
  return row.need === "missing" && !(value ?? "").trim();
}

/** Only the variables whose value changed, for every service that declares them. */
export function changedEnv(rows: readonly PlannedEnvDto[], choices: EnvChoices): EnvOverrideDto[] {
  return rows.flatMap((row, i) => {
    const value = choices[String(i)] ?? row.value;
    return value === row.value ? [] : row.services.map((service) => ({ service, name: row.name, value }));
  });
}

const directUrls = new Set([
  "APP_URL", "BASE_URL", "CSRF_TRUSTED_ORIGINS", "NEXTAUTH_URL", "NTFY_BASE_URL",
  "PHOTOPRISM_SITE_URL", "SYMFONY__ENV__DOMAIN_NAME", "TA_HOST",
]);

/** Suggest the direct app address only for bundled HTTP apps on a direct HTTP connection.
 * A public HTTPS proxy may have a different hostname, protocol or route for each service. */
export function suggestedEnv(
  rows: readonly PlannedEnvDto[], appId: string, port: number | null, location: Pick<Location, "hostname" | "protocol">,
) {
  const values = initialEnv(rows);
  if (!appId.startsWith("laros--") || !port || !location.hostname || location.protocol !== "http:") return values;
  const origin = new URL(`http://${location.hostname}:${port}`).origin;
  rows.forEach((row, i) => {
    if (row.need !== "missing") return;
    if (directUrls.has(row.name)) values[String(i)] = origin;
    if (row.name === "CMD_DOMAIN") values[String(i)] = location.hostname;
  });
  return values;
}
