// Docker space: usage, cleanup preview, cleanup and the weekly switch (`/api/v1/docker/space`).
import { request } from "./client";
import type { AutoCleanDto } from "./generated/AutoCleanDto";
import type { CleanupPlanDto } from "./generated/CleanupPlanDto";
import type { CleanupReportDto } from "./generated/CleanupReportDto";
import type { CleanupScopeDto } from "./generated/CleanupScopeDto";
import type { DockerSpaceDto } from "./generated/DockerSpaceDto";

const BASE = "/v1/docker/space";

/** Typed calls of the Docker space feature. */
export const dockerSpaceApi = {
  usage: () => request<DockerSpaceDto>("GET", BASE),
  /** What a cleanup of `scope` would remove and keep; removes nothing. */
  preview: (scope: CleanupScopeDto) => request<CleanupPlanDto>("POST", `${BASE}/preview`, scope),
  clean: (scope: CleanupScopeDto) => request<CleanupReportDto>("POST", `${BASE}/clean`, scope),
  auto: () => request<AutoCleanDto>("GET", `${BASE}/auto`),
  setAuto: (enabled: boolean) => request<AutoCleanDto>("PUT", `${BASE}/auto`, { enabled }),
};
