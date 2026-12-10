/**
 * How the Files player shows a video: the file itself, converted by the server when the
 * browser cannot play it, or a message when neither works.
 */
export type PlaybackMode = "direct" | "converted" | "failed";

/** The next mode after a playback error. */
export function afterError(mode: PlaybackMode): PlaybackMode {
  return mode === "direct" ? "converted" : "failed";
}

/**
 * A file the browser "plays" with sound but no picture (HEVC in Chrome, for example) counts
 * as unplayable: `videoWidth` stays 0 once the metadata is in.
 */
export function hasNoPicture(video: Pick<HTMLVideoElement, "videoWidth" | "videoHeight">): boolean {
  return video.videoWidth === 0 || video.videoHeight === 0;
}

/** Clock time for seconds: "1:05", or "1:02:03" past an hour; "0:00" when unknown. */
export function formatClock(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
  const whole = Math.floor(seconds);
  const h = Math.floor(whole / 3600);
  const m = Math.floor((whole % 3600) / 60);
  const s = String(whole % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

/** A seek target kept a few seconds before the end, so the restarted stream has something to play. */
export function seekStart(target: number, duration: number | null): number {
  const latest = duration === null ? target : Math.max(0, duration - 3);
  return Math.floor(Math.min(Math.max(0, target), latest));
}
