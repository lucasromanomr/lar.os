import { describe, expect, it } from "vitest";
import type { DiskMetrics } from "@/api/contracts";
import type { BackupsDto } from "@/api/generated/BackupsDto";
import type { ExposureDto } from "@/api/generated/ExposureDto";
import type { PlanDto } from "@/api/generated/PlanDto";
import { backupAttention, exposureAttention, storageAttention } from "./attention";

const now = Date.parse("2026-12-11T03:00:00Z");
const disk: DiskMetrics = { mountPoint: "/DATA", device: "sda", fsType: "ext4", totalBytes: 100, usedBytes: 80 };
const plan: PlanDto = {
  id: 1, folder: "Backups", createdAt: "2026-12-01T03:00:00Z", nextRun: null, lastTest: null,
  settings: {
    name: "Daily", system: true, allApps: false, apps: [], folders: [], stopApps: false,
    retention: { last: 1, daily: 0, weekly: 0, monthly: 0 },
    schedule: { enabled: true, repeat: "daily", time: "03:00" }, restoreTest: true,
  },
  lastRun: { id: 1, startedAt: "2026-12-09T03:00:00Z", finishedAt: null, state: "done", addedBytes: 0, items: [] },
};
const backups = (plans: PlanDto[]): BackupsDto => ({ available: true, busy: false, testingPlanId: null, restore: null, plans });
const tailnet: ExposureDto = { id: 1, routeId: 1, mode: "tailnet", port: 8443, active: true };

describe("server health checks", () => {
  it("shows whether storage was measured and picks the fullest measured volume", () => {
    expect(storageAttention(undefined).level).toBe("unknown");
    expect(storageAttention([{ ...disk, totalBytes: 0 }]).level).toBe("unknown");
    expect(storageAttention([{ ...disk, usedBytes: 79 }]).level).toBe("ok");
    expect(storageAttention([disk]).level).toBe("warning");
    expect(storageAttention([disk, { ...disk, mountPoint: "/", usedBytes: 96 }])).toMatchObject({
      level: "critical", vars: { path: "/", used: 96 },
    });
  });

  it("applies the daily grace period and respects weekly and disabled schedules", () => {
    expect(backupAttention(backups([plan]), now - 1).level).toBe("ok");
    expect(backupAttention(backups([plan]), now).message).toBe("monitor.attention.backupStale");
    const schedule = plan.settings.schedule;
    const weekly: PlanDto = { ...plan, settings: { ...plan.settings, schedule: { ...schedule, repeat: "weekly", weekday: "friday" } } };
    expect(backupAttention(backups([weekly]), now).level).toBe("ok");
    const manual = { ...plan, settings: { ...plan.settings, schedule: { ...schedule, enabled: false } } };
    expect(backupAttention(backups([manual]), now).level).toBe("ok");
  });

  it("reports failures and in-progress runs before showing a success", () => {
    const running: PlanDto = { ...plan, lastRun: { ...plan.lastRun!, state: "running" } };
    const interrupted: PlanDto = { ...plan, lastRun: { ...plan.lastRun!, state: "interrupted" } };
    expect(backupAttention(backups([running, interrupted]), now).message).toBe("monitor.attention.backupFailed");
    expect(backupAttention(backups([running]), now).level).toBe("checking");
    expect(backupAttention(backups([{ ...plan, lastRun: null }]), now).message).toBe("monitor.attention.backupNever");
    expect(backupAttention(backups([]), now).message).toBe("monitor.attention.backupNoPlans");
    expect(backupAttention(undefined, now).level).toBe("unknown");
  });

  it("counts public configuration and does not treat partial data as a clean check", () => {
    expect(exposureAttention([tailnet], undefined).level).toBe("unknown");
    expect(exposureAttention([tailnet], []).level).toBe("ok");
    const funnel: ExposureDto = { ...tailnet, mode: "funnel", active: false };
    expect(exposureAttention([funnel], undefined)).toMatchObject({
      level: "warning", message: "monitor.attention.publicPartial", vars: { count: 1 },
    });
    expect(exposureAttention([funnel, tailnet], [])).toMatchObject({
      level: "warning", message: "monitor.attention.publicFound", vars: { count: 1 },
    });
  });
});
