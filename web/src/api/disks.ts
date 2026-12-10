// Physical disks, their health and alerts (`/api/v1/disks`).
import { request } from "./client";
import type { DiskAlertDto } from "./generated/DiskAlertDto";
import type { DiskHealthDto } from "./generated/DiskHealthDto";
import type { DiskListDto } from "./generated/DiskListDto";
import type { MountedDto } from "./generated/MountedDto";

/** Typed calls of the disks feature. Names are device names (`sda`, `sda1`), never paths. */
export const disksApi = {
  list: () => request<DiskListDto>("GET", "/v1/disks"),
  /** Runs a fresh SMART read of one disk. */
  health: (disk: string) => request<DiskHealthDto>("GET", `/v1/disks/${encodeURIComponent(disk)}/health`),
  mount: (partition: string) => request<MountedDto>("POST", `/v1/disks/${encodeURIComponent(partition)}/mount`),
  unmount: (partition: string) => request<void>("POST", `/v1/disks/${encodeURIComponent(partition)}/unmount`),
  alerts: () => request<DiskAlertDto[]>("GET", "/v1/disks/alerts"),
  dismissAlert: (id: number) => request<void>("POST", `/v1/disks/alerts/${id}/dismiss`),
};
