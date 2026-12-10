// Pure queue rules for the audio player, kept apart from the <audio> element so they can be
// tested without a browser.

/** One playable file: a path under the files root and the name shown to the user. */
export type Track = { path: string; name: string };

/** Pressing "previous" this far into a track restarts it instead of going back. */
export const RESTART_AFTER_SECONDS = 3;

/** The track after `index`, or null at the end of the queue (the player stops there). */
export function nextIndex(index: number, length: number): number | null {
  return index + 1 < length ? index + 1 : null;
}

/** What "previous" does: restart the current track, or step back one (never before the first). */
export function previousAction(index: number, currentTime: number): "restart" | number {
  if (currentTime > RESTART_AFTER_SECONDS || index === 0) return "restart";
  return index - 1;
}

/**
 * Builds the queue for a track picked in a folder: the folder's audio files in their shown
 * order, starting point included. A track missing from the list plays alone.
 */
export function buildQueue(track: Track, siblings: readonly Track[]): { queue: Track[]; index: number } {
  const index = siblings.findIndex((item) => item.path === track.path);
  return index === -1 ? { queue: [track], index: 0 } : { queue: [...siblings], index };
}

/** Name without its extension, used as the title ("song.mp3" → "song"). */
export function trackTitle(track: Track): string {
  const dot = track.name.lastIndexOf(".");
  return dot > 0 ? track.name.slice(0, dot) : track.name;
}

/** The folder a track sits in, shown under the title ("Music/Album/a.mp3" → "Album"). */
export function trackFolder(track: Track): string {
  const parts = track.path.split("/").filter(Boolean);
  return parts.length > 1 ? (parts.at(-2) ?? "") : "";
}

/** Clock time for a position in seconds: "1:05", or "1:02:03" past an hour; "0:00" when unknown. */
export function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
  const whole = Math.floor(seconds);
  const h = Math.floor(whole / 3600);
  const m = Math.floor((whole % 3600) / 60);
  const s = String(whole % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}
