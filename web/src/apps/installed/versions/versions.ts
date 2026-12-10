// How an app's image versions read on screen: the running build and what is newer.
import type { ServiceImageDto } from "@/api/appJobs";
import type { MessageKey, Vars } from "@/i18n";

/** A translation key with its values. */
export type Text = { key: MessageKey; vars?: Vars };

const DAY_MS = 24 * 60 * 60 * 1000;

/** Whole days between `builtAt` and `now`; `null` without a build date. */
export function ageInDays(builtAt: string | null, now: number): number | null {
  if (builtAt === null) return null;
  const built = Date.parse(builtAt);
  return Number.isNaN(built) ? null : Math.max(0, Math.floor((now - built) / DAY_MS));
}

/** `12 days ago` in the user's language. */
export function formatAge(days: number, locale: string): string {
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(-days, "day");
}

/**
 * The running version. A fixed tag or a version label reads as itself; a moving tag without
 * a label reads as the tag plus the build digest, because the tag alone says nothing.
 */
export function runningText(s: ServiceImageDto, now: number, locale: string): Text {
  const tag = s.tag ?? "latest";
  if (!s.moving) return { key: "installed.versions.fixed", vars: { version: s.currentVersion } };
  if (s.currentVersion !== s.currentDigest) return { key: "installed.versions.labelled", vars: { version: s.currentVersion, tag } };
  const days = ageInDays(s.builtAt, now);
  const build = s.currentDigest ?? "";
  if (days === null) return { key: "installed.versions.build", vars: { tag, build } };
  return { key: "installed.versions.buildAge", vars: { tag, build, age: formatAge(days, locale) } };
}

/** What is newer for the service, or `null` when nothing is. */
export function availableText(s: ServiceImageDto): Text | null {
  if (s.kind === "newBuild") return { key: "installed.versions.newBuild", vars: { tag: s.tag ?? "latest" } };
  if (s.kind === "version") return { key: "installed.update", vars: { version: s.availableVersion ?? "" } };
  return null;
}

/** Whether any service has only a new build (no new version) waiting. */
export function onlyNewBuilds(services: readonly ServiceImageDto[]): boolean {
  return services.some((s) => s.kind === "newBuild") && !services.some((s) => s.kind === "version");
}
