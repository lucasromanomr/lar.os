// Volumes API: USB drives and network shares mounted under `Volumes/` (docs/features/volumes.md).
import { request } from "./client";
import type { VolumeDto } from "./generated/VolumeDto";

export type { VolumeDto as Volume } from "./generated/VolumeDto";
export type { VolumeKindDto as VolumeKind } from "./generated/VolumeKindDto";

export const volumesApi = {
  list: () => request<VolumeDto[]>("GET", "/v1/volumes"),
};
