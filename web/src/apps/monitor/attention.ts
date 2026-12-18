import type { DiskMetrics } from "@/api/contracts";
import type { BackupsDto } from "@/api/generated/BackupsDto";
import type { ExposureDto } from "@/api/generated/ExposureDto";
import type { PlanDto } from "@/api/generated/PlanDto";
import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { MessageKey, Vars } from "@/i18n";
import { usagePercent } from "@/lib/format";

/** One health reading. Missing and pending evidence have their own levels. */
export type Attention = {
  level: "ok" | "warning" | "critical" | "unknown" | "checking";
  message: MessageKey;
  vars?: Vars;
};

/** No reading has arrived yet. */
export const CHECKING: Attention = { level: "checking", message: "common.loading" };

const UNKNOWN: Attention = { level: "unknown", message: "monitor.attention.unknown" };
const DAY_MS = 86_400_000;

/** Reports the fullest filesystem whose capacity could be read. */
export function storageAttention(disks: readonly DiskMetrics[] | undefined): Attention {
  const measured = disks?.filter((disk) => disk.totalBytes > 0);
  if (!measured?.length) return UNKNOWN;
  const fullest = measured.reduce((a, b) =>
    usagePercent(b.usedBytes, b.totalBytes) > usagePercent(a.usedBytes, a.totalBytes) ? b : a);
  const used = usagePercent(fullest.usedBytes, fullest.totalBytes);
  if (used < 80) return { level: "ok", message: "monitor.attention.storageOk" };
  return {
    level: used >= 90 ? "critical" : "warning",
    message: "monitor.attention.storageLow",
    vars: { path: fullest.mountPoint, used: Math.floor(used) },
  };
}

function backupAgeLimit(plan: PlanDto): number {
  return (plan.settings.schedule.repeat === "daily" ? 2 : 8) * DAY_MS;
}

/** Summarizes backup runs and test outcomes for all configured plans. */
export function backupAttention(data: BackupsDto | undefined, now: number): Attention {
  if (!data) return UNKNOWN;
  if (!data.available) return { level: "warning", message: "monitor.attention.backupUnavailable" };
  if (!data.plans.length) return { level: "warning", message: "monitor.attention.backupNoPlans" };
  if (data.plans.some((plan) => plan.lastRun?.state === "failed" || plan.lastRun?.state === "interrupted" || plan.lastTest?.passed === false)) {
    return { level: "warning", message: "monitor.attention.backupFailed" };
  }
  if (data.plans.some((plan) => !plan.lastRun)) return { level: "warning", message: "monitor.attention.backupNever" };
  for (const plan of data.plans) {
    const run = plan.lastRun;
    if (run?.state !== "done" || !plan.settings.schedule.enabled) continue;
    const finishedAt = Date.parse(run.finishedAt ?? run.startedAt);
    if (!Number.isFinite(finishedAt)) return UNKNOWN;
    if (now - finishedAt >= backupAgeLimit(plan)) return { level: "warning", message: "monitor.attention.backupStale" };
  }
  if (data.plans.some((plan) => plan.lastRun?.state === "running")) {
    return { level: "checking", message: "monitor.attention.backupRunning" };
  }
  return { level: "ok", message: "monitor.attention.backupOk" };
}

/** Counts configured public entries. Private tailnet entries do not contribute. */
export function exposureAttention(exposures: ExposureDto[] | undefined, publications: PublicationDto[] | undefined): Attention {
  const count = (exposures?.filter((entry) => entry.mode === "funnel").length ?? 0) + (publications?.length ?? 0);
  if (count) return {
    level: "warning",
    message: exposures && publications ? "monitor.attention.publicFound" : "monitor.attention.publicPartial",
    vars: { count },
  };
  return exposures && publications ? { level: "ok", message: "monitor.attention.publicNone" } : UNKNOWN;
}
