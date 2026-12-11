// Media API: thin wrappers over `/api/v1/media` (see docs/features/video-conversion.md).
import { request } from "./client";
import type { AccelerationDto } from "./generated/AccelerationDto";
import type { VideoInfoDto } from "./generated/VideoInfoDto";

export type { VideoInfoDto as VideoInfo } from "./generated/VideoInfoDto";
export type { AccelerationDto as Acceleration } from "./generated/AccelerationDto";

const q = encodeURIComponent;

export const mediaApi = {
  /** Length of a video and what converts it, asked before playing it converted. */
  videoInfo: (path: string) => request<VideoInfoDto>("GET", `/v1/media/video?path=${q(path)}`),
  /** What conversions decode and encode on (GPU or processor). */
  acceleration: () => request<AccelerationDto>("GET", "/v1/media/acceleration"),
};

/** The video converted on the server to MP4 every browser plays, from `start` seconds on. */
export function videoStreamUrl(path: string, start = 0): string {
  return `/api/v1/media/video/stream?path=${q(path)}&start=${Math.max(0, Math.floor(start))}`;
}
