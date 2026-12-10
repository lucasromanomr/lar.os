// Window manager state for the desktop layout. Pure functions, no DOM: the components
// measure the workspace and pass its size in as `bounds`.

export type Rect = { x: number; y: number; w: number; h: number };
export type Bounds = { width: number; height: number };
export type Edge = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";

export type Win = Rect & { id: string; z: number; minimized: boolean; maximized: boolean };
/** `windows` keeps opening order (what the dock shows); stacking lives in `z`. */
export type WmState = { windows: Win[]; nextZ: number };
export type SavedGeometry = Rect & { maximized: boolean };

export const MIN_W = 320;
export const MIN_H = 220;
export const TITLE_H = 44;
/** Horizontal pixels of a window that always stay on screen, so it can be dragged back. */
export const KEEP_VISIBLE = 96;
const CASCADE = 28;

export const emptyWm: WmState = { windows: [], nextZ: 1 };

export function clampRect(rect: Rect, bounds: Bounds): Rect {
  const w = Math.max(Math.min(rect.w, bounds.width), Math.min(MIN_W, bounds.width));
  const h = Math.max(Math.min(rect.h, bounds.height), Math.min(MIN_H, bounds.height));
  const x = Math.min(Math.max(rect.x, KEEP_VISIBLE - w), bounds.width - KEEP_VISIBLE);
  const y = Math.min(Math.max(rect.y, 0), Math.max(0, bounds.height - TITLE_H));
  return { x: Math.round(x), y: Math.round(y), w: Math.round(w), h: Math.round(h) };
}

/** Where a window without saved geometry first appears: centred, cascading per open window. */
export function defaultRect(index: number, bounds: Bounds): Rect {
  const w = Math.min(960, Math.round(bounds.width * 0.8));
  const h = Math.min(660, Math.round(bounds.height * 0.85));
  const offset = (index % 6) * CASCADE;
  return clampRect(
    { x: (bounds.width - w) / 2 + offset, y: (bounds.height - h) / 3 + offset, w, h },
    bounds,
  );
}

function update(state: WmState, id: string, change: (win: Win) => Partial<Win>): WmState {
  return {
    ...state,
    windows: state.windows.map((win) => (win.id === id ? { ...win, ...change(win) } : win)),
  };
}

/** Opens the window, or restores and raises it when it is already open. */
export function openWindow(state: WmState, id: string, bounds: Bounds, saved?: SavedGeometry): WmState {
  if (state.windows.some((win) => win.id === id)) return focusWindow(state, id);
  const rect = saved ? clampRect(saved, bounds) : defaultRect(state.windows.length, bounds);
  const win: Win = { id, ...rect, z: state.nextZ, minimized: false, maximized: saved?.maximized ?? false };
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

export function toggleMaximize(state: WmState, id: string): WmState {
  return focusWindow(update(state, id, (win) => ({ maximized: !win.maximized })), id);
}

export function setWindowRect(state: WmState, id: string, rect: Rect, bounds: Bounds): WmState {
  return update(state, id, () => clampRect(rect, bounds));
}

/** Keeps every window reachable after the browser window changes size. */
export function clampAll(state: WmState, bounds: Bounds): WmState {
  return { ...state, windows: state.windows.map((win) => ({ ...win, ...clampRect(win, bounds) })) };
}

/** The focused window: highest `z` among the visible ones. */
export function topWindow(state: WmState): Win | undefined {
  let top: Win | undefined;
  for (const win of state.windows) {
    if (!win.minimized && (!top || win.z > top.z)) top = win;
  }
  return top;
}

/** New rectangle while dragging `edge` by (dx, dy); the opposite edge stays put. */
export function resizeRect(start: Rect, edge: Edge, dx: number, dy: number): Rect {
  let { x, y, w, h } = start;
  if (edge.includes("e")) w = Math.max(MIN_W, start.w + dx);
  if (edge.includes("s")) h = Math.max(MIN_H, start.h + dy);
  if (edge.includes("w")) {
    w = Math.max(MIN_W, start.w - dx);
    x = start.x + start.w - w;
  }
  if (edge.includes("n")) {
    h = Math.max(MIN_H, start.h - dy);
    y = start.y + start.h - h;
  }
  return { x, y, w, h };
}
