// Files preferences, kept per device in localStorage (like animations): a phone may want the
// list view while the desktop keeps icons. Anything unreadable falls back to the defaults.
import { parseSorts, SORT_KEYS, type LocationSort, type Sort, type SortKey } from "./sort";

export type FilesPrefs = {
  /** How folders open. */
  view: "icons" | "list" | "columns";
  /** Default for locations without their own order. */
  sort: Sort;
  sorts: readonly LocationSort[];
  showRecents: boolean;
  /** Folders before files, as Finder does by default. */
  foldersFirst: boolean;
  /** Names starting with a dot (".git", ".DS_Store"). */
  showHidden: boolean;
  /** Pictures of photos, videos and PDFs in the icon view; off saves the Pi's CPU. */
  thumbnails: boolean;
  /** Ask before moving items to the Trash (they can be restored from there). */
  confirmTrash: boolean;
  /** The video player starts the next video of the folder when one ends. */
  autoplayNext: boolean;
  /** What ← and → do in the video player (Shift + arrow does the other). */
  arrowKeys: "videos" | "seek";
  /** Seconds one seek key jumps. */
  seekStep: number;
  /** Speed every video starts at. */
  playbackRate: number;
  /** Keep the last volume and mute between videos and visits. */
  rememberVolume: boolean;
};

/** Seek steps offered in Settings, in seconds. */
export const SEEK_STEPS: readonly number[] = [5, 10, 15, 30];
/** Playback speeds offered in Settings and reached with the speed keys. */
export const PLAYBACK_RATES: readonly number[] = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];

export const DEFAULT_PREFS: FilesPrefs = {
  view: "icons",
  sort: { key: "name", ascending: true },
  sorts: [],
  showRecents: true,
  foldersFirst: true,
  showHidden: false,
  thumbnails: true,
  confirmTrash: false,
  autoplayNext: true,
  arrowKeys: "videos",
  seekStep: 10,
  playbackRate: 1,
  rememberVolume: true,
};

const bool = (value: unknown, fallback: boolean) => (typeof value === "boolean" ? value : fallback);
const oneOf = (value: unknown, allowed: readonly number[], fallback: number) =>
  typeof value === "number" && allowed.includes(value) ? value : fallback;

/** Prefs from stored JSON, keeping only valid fields. */
export function parsePrefs(text: string | null): FilesPrefs {
  let raw: Record<string, unknown> = {};
  try {
    const parsed: unknown = text ? JSON.parse(text) : {};
    if (parsed && typeof parsed === "object") raw = parsed as Record<string, unknown>;
  } catch {
    return DEFAULT_PREFS;
  }
  const sort = (raw.sort ?? {}) as Record<string, unknown>;
  const d = DEFAULT_PREFS;
  return {
    view: raw.view === "list" || raw.view === "columns" ? raw.view : "icons",
    sort: {
      key: SORT_KEYS.includes(sort.key as SortKey) ? (sort.key as SortKey) : d.sort.key,
      ascending: bool(sort.ascending, d.sort.ascending),
    },
    sorts: parseSorts(raw.sorts),
    showRecents: bool(raw.showRecents, d.showRecents),
    foldersFirst: bool(raw.foldersFirst, d.foldersFirst),
    showHidden: bool(raw.showHidden, d.showHidden),
    thumbnails: bool(raw.thumbnails, d.thumbnails),
    confirmTrash: bool(raw.confirmTrash, d.confirmTrash),
    autoplayNext: bool(raw.autoplayNext, d.autoplayNext),
    arrowKeys: raw.arrowKeys === "seek" ? "seek" : "videos",
    seekStep: oneOf(raw.seekStep, SEEK_STEPS, d.seekStep),
    playbackRate: oneOf(raw.playbackRate, PLAYBACK_RATES, d.playbackRate),
    rememberVolume: bool(raw.rememberVolume, d.rememberVolume),
  };
}

/** Whether an item shows with these prefs (dot-files are hidden unless asked for). */
export function isShown(name: string, prefs: Pick<FilesPrefs, "showHidden">): boolean {
  return prefs.showHidden || !name.startsWith(".");
}
