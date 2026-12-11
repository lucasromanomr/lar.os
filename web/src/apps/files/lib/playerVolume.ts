// The video player's last volume and mute, kept per device (like the other Files prefs) when
// "Remember volume" is on.
const KEY = "lar.files.volume";

/** Volume (0–1) and mute of the player. */
export type PlayerVolume = { volume: number; muted: boolean };

const FULL: PlayerVolume = { volume: 1, muted: false };

/** The stored volume, or full volume when nothing valid is stored. */
export function readVolume(): PlayerVolume {
  try {
    const raw: unknown = JSON.parse(globalThis.localStorage?.getItem(KEY) ?? "null");
    if (!raw || typeof raw !== "object") return FULL;
    const { volume, muted } = raw as Record<string, unknown>;
    return {
      volume: typeof volume === "number" && volume >= 0 && volume <= 1 ? volume : 1,
      muted: muted === true,
    };
  } catch {
    return FULL;
  }
}

/** Stores the volume for the next video and visit. */
export function saveVolume(value: PlayerVolume): void {
  try {
    globalThis.localStorage?.setItem(KEY, JSON.stringify(value));
  } catch {
    // Storage blocked: the volume just isn't remembered.
  }
}
