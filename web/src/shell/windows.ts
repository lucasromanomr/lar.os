// Window manager state for the desktop layout. Pure functions, no DOM: the components
// measure the usable area and pass it in. Geometry helpers live in `geometry.ts`.

import {
  type Bounds,
  type MinSize,
  type Rect,
  type SnapZone,
  MIN_SIZE,
  clampRect,
  defaultRect,
  isSnapZone,
  snapRect,
} from "./geometry";

/**
 * One open window. `x/y/w/h` is always the free (unsnapped) geometry; when `snap` is set
 * the window is drawn in its snap zone and goes back to `x/y/w/h` when it leaves it.
 */
export type Win = Rect & { id: string; z: number; minimized: boolean; snap: SnapZone | null };
/** `windows` keeps opening order (what the Dock shows); stacking lives in `z`. */
export type WmState = { windows: Win[]; nextZ: number };
export type SavedGeometry = Rect & { snap: SnapZone | null };
export type OpenOptions = { saved?: SavedGeometry; size: { w: number; h: number }; min?: MinSize };

export const emptyWm: WmState = { windows: [], nextZ: 1 };

function update(state: WmState, id: string, change: (win: Win) => Partial<Win>): WmState {
  return {
    ...state,
    windows: state.windows.map((win) => (win.id === id ? { ...win, ...change(win) } : win)),
  };
}

/** Reads geometry saved by any earlier version; anything malformed is dropped. */
export function parseSaved(raw: unknown): SavedGeometry | undefined {
  if (!raw || typeof raw !== "object") return undefined;
  const r = raw as Record<string, unknown>;
  const nums = [r.x, r.y, r.w, r.h];
  if (!nums.every((n) => typeof n === "number" && Number.isFinite(n))) return undefined;
  const snap = isSnapZone(r.snap) ? r.snap : r.maximized === true ? "fill" : null;
  return { x: r.x as number, y: r.y as number, w: r.w as number, h: r.h as number, snap };
}

/** Opens the window, or restores and raises it when it is already open. */
export function openWindow(state: WmState, id: string, area: Bounds, options: OpenOptions): WmState {
  if (state.windows.some((win) => win.id === id)) return focusWindow(state, id);
  const { saved, size, min = MIN_SIZE } = options;
  const rect = saved ? clampRect(saved, area, min) : defaultRect(state.windows.length, area, size);
  const win: Win = { id, ...rect, z: state.nextZ, minimized: false, snap: saved?.snap ?? null };
  return { windows: [...state.windows, win], nextZ: state.nextZ + 1 };
}

/** Raises the window to the top and un-minimises it. */
export function focusWindow(state: WmState, id: string): WmState {
  const win = state.windows.find((w) => w.id === id);
  if (!win) return state;
  if (!win.minimized && win.z === state.nextZ - 1) return state;
  return { ...update(state, id, () => ({ z: state.nextZ, minimized: false })), nextZ: state.nextZ + 1 };
}

export function closeWindow(state: WmState, id: string): WmState {
  return { ...state, windows: state.windows.filter((win) => win.id !== id) };
}

export function minimizeWindow(state: WmState, id: string): WmState {
  return update(state, id, () => ({ minimized: true }));
}

/** Puts the window in a snap zone (or takes it out with null), keeping its free geometry. */
export function snapWindow(state: WmState, id: string, zone: SnapZone | null): WmState {
  return focusWindow(update(state, id, () => ({ snap: zone })), id);
}

/** Green button and double-click on the title: fill the usable area, or go back. */
export function toggleZoom(state: WmState, id: string): WmState {
  const win = state.windows.find((w) => w.id === id);
  return win ? snapWindow(state, id, win.snap === "fill" ? null : "fill") : state;
}

/** Sets the free geometry and leaves any snap zone. */
export function setWindowRect(state: WmState, id: string, rect: Rect, area: Bounds, min: MinSize = MIN_SIZE): WmState {
  return update(state, id, () => ({ ...clampRect(rect, area, min), snap: null }));
}

/** Keeps every window reachable after the browser window changes size. */
export function clampAll(state: WmState, area: Bounds): WmState {
  return { ...state, windows: state.windows.map((win) => ({ ...win, ...clampRect(win, area) })) };
}

/** The rectangle a window is drawn at right now. */
export function shownRect(win: Win, area: Bounds): Rect {
  return win.snap ? snapRect(win.snap, area) : { x: win.x, y: win.y, w: win.w, h: win.h };
}

/** The focused window: highest `z` among the visible ones. */
export function topWindow(state: WmState): Win | undefined {
  let top: Win | undefined;
  for (const win of state.windows) {
    if (!win.minimized && (!top || win.z > top.z)) top = win;
  }
  return top;
}
