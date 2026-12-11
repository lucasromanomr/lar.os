// Backups: plans, runs, copies and restores (`/api/v1/backups`).
import { request } from "./client";
import type { BackupsDto } from "./generated/BackupsDto";
import type { CreatedPlanDto } from "./generated/CreatedPlanDto";
import type { NewPlanDto } from "./generated/NewPlanDto";
import type { PlanSettingsDto } from "./generated/PlanSettingsDto";
import type { RecoveryRepositoryDto } from "./generated/RecoveryRepositoryDto";
import type { RestoreDto } from "./generated/RestoreDto";
import type { RestoreToDto } from "./generated/RestoreToDto";
import type { RunDto } from "./generated/RunDto";
import type { SnapshotDto } from "./generated/SnapshotDto";

const plan = (id: number) => `/v1/backups/plans/${id}`;

/** Typed calls of the backups feature. */
export const backupsApi = {
  overview: () => request<BackupsDto>("GET", "/v1/backups"),
  /** Creates the repository in an empty folder, or opens the copies already there. */
  create: (body: NewPlanDto) => request<CreatedPlanDto>("POST", "/v1/backups/plans", body),
  update: (id: number, settings: PlanSettingsDto) => request<void>("PUT", plan(id), settings),
  /** Forgets the plan; its copies stay in the folder. */
  remove: (id: number) => request<void>("DELETE", plan(id)),
  run: (id: number) => request<RunDto>("POST", `${plan(id)}/run`),
  /** Starts the restore test: check the copies, restore one and look for stale items. */
  test: (id: number) => request<void>("POST", `${plan(id)}/test`),
  runs: (id: number) => request<RunDto[]>("GET", `${plan(id)}/runs`),
  snapshots: (id: number) => request<SnapshotDto[]>("GET", `${plan(id)}/snapshots`),
  restore: (id: number, snapshot: string, to: RestoreToDto) =>
    request<RestoreDto>("POST", `${plan(id)}/snapshots/${encodeURIComponent(snapshot)}/restore`, { to }),
  recoveryCopies: (repository: RecoveryRepositoryDto) =>
    request<SnapshotDto[]>("POST", "/v1/backups/recovery/snapshots", repository),
  recover: (repository: RecoveryRepositoryDto, snapshot: string) =>
    request<RestoreDto>("POST", `/v1/backups/recovery/snapshots/${encodeURIComponent(snapshot)}/restore`, repository),
};
