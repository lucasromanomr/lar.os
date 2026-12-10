// Window manager state: which windows are open, their stacking, geometry and snap zone.
// Every operation is a pure function `(state, ...) => state`, used from a reducer.

import { type Bounds, MIN_SIZE, type Rect, type Size, clampRect, defaultRect, desktopReserve } from "./geometry";
import { type SnapZone, zoneRect } from "./snap";

export type Win = {
  id: string;
  /** Where the window is drawn. For a snapped window this is the zone's rectangle. */
  rect: Rect;
  /** Geometry to return to when a snapped window is un-snapped. */
  restore: Rect | null;
  zone: SnapZone | null;
  minimized: boolean;
  /** Stacking order: the highest is in front. */
  z: number;
  min: Size;
};

/** `windows` keeps opening order (what the Dock shows); stacking lives in `z`. */
export type WmState = { windows: Win[]; nextZ: number };

/** What the desktop remembers about a window between visits. */
export type SavedGeometry = { rect: Rect; zone: SnapZone | null };

export const emptyWm: WmState = { windows: [], nextZ: 1 };

function update(state: WmState, id: string, change: (win: Win) => Partial<Win>): WmState {
  return { ...state, windows: state.windows.map((win) => (win.id === id ? { ...win, ...change(win) } : win)) };
}

export type OpenOptions = { bounds: Bounds; preferred: Size; min?: Size; saved?: SavedGeometry };

/** Opens the window, or restores and raises it when it is already open. */
export function openWindow(state: WmState, id: string, { bounds, preferred, min = MIN_SIZE, saved }: OpenOptions): WmState {
  if (state.windows.some((win) => win.id === id)) return focusWindow(state, id);
  const free = saved ? clampRect(saved.rect, bounds, min) : defaultRect(state.windows.length, bounds, preferred, desktopReserve(bounds), min);
  const zone = saved?.zone ?? null;
  const win: Win = {
    id,
    rect: zone ? zoneRect(zone, bounds) : free,
    restore: zone ? free : null,
    zone,
    minimized: false,
    z: state.nextZ,
    min,
  };
  return { windows: [...state.windows, win], nextZ: state.nextZ + 1 };
}

/** Raises the window to the front and un-minimises it. */
export function focusWindow(state: WmState, id: string): WmState {
  const win = state.windows.find((w) => w.id === id);
  if (!win || (!win.minimized && win.z === state.nextZ - 1)) return state;
  return { ...update(state, id, () => ({ z: state.nextZ, minimized: false })), nextZ: state.nextZ + 1 };
}

export function closeWindow(state: WmState, id: string): WmState {
  return { ...state, windows: state.windows.filter((win) => win.id !== id) };
}

export function minimizeWindow(state: WmState, id: string): WmState {
  return update(state, id, () => ({ minimized: true }));
}

/** Moves or resizes a free window. A snapped window becomes free at the new geometry. */
export function setRect(state: WmState, id: string, rect: Rect, bounds: Bounds): WmState {
  return update(state, id, (win) => ({ rect: clampRect(rect, bounds, win.min), zone: null, restore: null }));
}

/** Snaps the window into a zone, remembering its free geometry the first time. */
export function snapWindow(state: WmState, id: string, zone: SnapZone, bounds: Bounds): WmState {
  const snapped = update(state, id, (win) => ({ zone, rect: zoneRect(zone, bounds), restore: win.restore ?? win.rect }));
  return focusWindow(snapped, id);
}

/** Back to the free geometry it had before snapping; `rect` overrides where it lands. */
export function unsnapWindow(state: WmState, id: string, bounds: Bounds, rect?: Rect): WmState {
  return update(state, id, (win) => {
    if (!win.zone) return {};
    const target = rect ?? win.restore ?? win.rect;
    return { zone: null, restore: null, rect: clampRect(target, bounds, win.min) };
  });
}

/** Zoom button and double-click on the title: maximize, or restore when already maximized. */
export function toggleMaximize(state: WmState, id: string, bounds: Bounds): WmState {
  const win = state.windows.find((w) => w.id === id);
  if (!win) return state;
  return win.zone === "maximize" ? focusWindow(unsnapWindow(state, id, bounds), id) : snapWindow(state, id, "maximize", bounds);
}

/** After the browser window changes size: snapped windows refill their zone, free ones stay reachable. */
export function relayout(state: WmState, bounds: Bounds): WmState {
  return {
    ...state,
    windows: state.windows.map((win) => ({
      ...win,
      rect: win.zone ? zoneRect(win.zone, bounds) : clampRect(win.rect, bounds, win.min),
    })),
  };
}

/** The focused window: the highest `z` among the visible ones. */
export function topWindow(state: WmState): Win | undefined {
  let top: Win | undefined;
  for (const win of state.windows) if (!win.minimized && (!top || win.z > top.z)) top = win;
  return top;
}

/** What to persist for a window: its free geometry and the zone it sits in. */
export function geometryOf(win: Win): SavedGeometry {
  return { rect: win.restore ?? win.rect, zone: win.zone };
}
