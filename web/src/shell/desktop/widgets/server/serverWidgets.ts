// Pure helpers of the server widgets: app network speed from two samples, counts of apps by
// state, and the worst disk health.
import type { AppUsageDto } from "@/api/generated/AppUsageDto";
import type { HealthStatusDto } from "@/api/generated/HealthStatusDto";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import type { PresenceDto } from "@/api/generated/PresenceDto";

/** Download and upload speed of an app between two samples taken `seconds` apart; null without two network readings. */
export function appRates(before: AppUsageDto | undefined, after: AppUsageDto | undefined, seconds: number): { rx: number; tx: number } | null {
  if (!before?.network || !after?.network || seconds <= 0) return null;
  // A restart resets the counters: read it as no traffic rather than a negative speed.
  const rate = (a: number, b: number) => Math.max(0, b - a) / seconds;
  return { rx: rate(before.network.rxBytes, after.network.rxBytes), tx: rate(before.network.txBytes, after.network.txBytes) };
}

/** How an app's state reads at a glance: fine, off, busy (a job runs) or a problem. */
export type Mood = "ok" | "off" | "busy" | "bad";

export function moodOf(presence: PresenceDto): Mood {
  switch (presence) {
    case "running":
      return "ok";
    case "stopped":
      return "off";
    case "error":
    case "partial":
    case "unknown":
      return "bad";
    default:
      return "busy";
  }
}

/** Apps per mood. */
export function countMoods(presences: readonly PresenceDto[]): Record<Mood, number> {
  const counts: Record<Mood, number> = { ok: 0, off: 0, busy: 0, bad: 0 };
  for (const presence of presences) counts[moodOf(presence)] += 1;
  return counts;
}

const RANK: Record<HealthStatusDto, number> = { healthy: 0, unknown: 1, warning: 2, failing: 3 };

/** The worst health among the disks that have been read; `unknown` when none has. */
export function worstHealth(disks: readonly PhysicalDiskDto[]): HealthStatusDto {
  const read = disks.flatMap((disk) => (disk.health ? [disk.health.status] : []));
  if (read.length === 0) return "unknown";
  return read.reduce((worst, status) => (RANK[status] > RANK[worst] ? status : worst));
}

/** Mood of a disk health, for its dot. */
export function healthMood(status: HealthStatusDto): Mood {
  return ({ healthy: "ok", unknown: "off", warning: "busy", failing: "bad" } as const)[status];
}

/** The hottest disk temperature read, if any. */
export function hottest(disks: readonly PhysicalDiskDto[]): number | null {
  const temps = disks.flatMap((disk) => disk.health?.temperatureCelsius ?? []);
  return temps.length ? Math.max(...temps) : null;
}
