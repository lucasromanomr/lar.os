// Media API: thin wrappers over `/api/v1/media` (see docs/features/video-conversion.md).
import { request } from "./client";
import type { VideoInfoDto } from "./generated/VideoInfoDto";

export type { VideoInfoDto as VideoInfo } from "./generated/VideoInfoDto";

const q = encodeURIComponent;

export const mediaApi = {
  /** Length and encoder of a video, asked before playing it converted. */
  videoInfo: (path: string) => request<VideoInfoDto>("GET", `/v1/media/video?path=${q(path)}`),
};

/** The video converted on the server to MP4 every browser plays, from `start` seconds on. */
export function videoStreamUrl(path: string, start = 0): string {
  return `/api/v1/media/video/stream?path=${q(path)}&start=${Math.max(0, Math.floor(start))}`;
}
