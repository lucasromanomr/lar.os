// Keyboard shortcuts of the Files video player, as a pure mapping from a key press to an
// action, so the arrow behaviour chosen in Settings > Files is tested without a browser.
import { PLAYBACK_RATES, type FilesPrefs } from "./filesPrefs";

/** What a key press asks the player to do. */
export type PlayerAction =
  | { kind: "video"; delta: -1 | 1 }
  | { kind: "seek"; seconds: number }
  | { kind: "volume"; delta: number }
  | { kind: "mute" }
  | { kind: "play" }
  | { kind: "fullscreen" }
  | { kind: "rate"; delta: -1 | 1 };

/** The parts of a keyboard event the mapping reads. */
export type KeyPress = Pick<KeyboardEvent, "key" | "shiftKey" | "altKey" | "ctrlKey" | "metaKey">;

/** Volume change of one ↑/↓ press (0–1 scale). */
export const VOLUME_STEP = 0.1;

/**
 * The action for a key, or `null` when the player leaves it alone. ← and → follow
 * `prefs.arrowKeys`, and Shift + arrow does the other thing, so both stay one press away.
 */
export function playerAction(press: KeyPress, prefs: Pick<FilesPrefs, "arrowKeys" | "seekStep">): PlayerAction | null {
  if (press.altKey || press.ctrlKey || press.metaKey) return null;
  const step = prefs.seekStep;
  const key = press.key.length === 1 ? press.key.toLowerCase() : press.key;
  if (key === "ArrowLeft" || key === "ArrowRight") {
    const forward = key === "ArrowRight";
    const videos = (prefs.arrowKeys === "videos") !== press.shiftKey;
    return videos ? { kind: "video", delta: forward ? 1 : -1 } : { kind: "seek", seconds: forward ? step : -step };
  }
  switch (key) {
    case "j": return { kind: "seek", seconds: -step };
    case "l": return { kind: "seek", seconds: step };
    case "n": return { kind: "video", delta: 1 };
    case "p": return { kind: "video", delta: -1 };
    case "ArrowUp": return { kind: "volume", delta: VOLUME_STEP };
    case "ArrowDown": return { kind: "volume", delta: -VOLUME_STEP };
    case "m": return { kind: "mute" };
    case " ":
    case "k": return { kind: "play" };
    case "f": return { kind: "fullscreen" };
    case "<":
    case ",": return press.shiftKey || key === "<" ? { kind: "rate", delta: -1 } : null;
    case ">":
    case ".": return press.shiftKey || key === ">" ? { kind: "rate", delta: 1 } : null;
    default: return null;
  }
}

/** The next speed from the offered list, staying at its ends. */
export function nextRate(current: number, delta: -1 | 1): number {
  const index = PLAYBACK_RATES.findIndex((rate) => rate >= current);
  const at = index === -1 ? PLAYBACK_RATES.length - 1 : index;
  const next = Math.min(Math.max(at + delta, 0), PLAYBACK_RATES.length - 1);
  return PLAYBACK_RATES[next] ?? current;
}

/** A volume kept between 0 and 1, rounded to tenths so repeated steps land on round values. */
export function clampVolume(volume: number): number {
  return Math.round(Math.min(Math.max(volume, 0), 1) * 10) / 10;
}
