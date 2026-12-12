import { useEffect, useMemo, useReducer, useRef } from "react";
import { findApp } from "@/apps/registry";
import type { Bounds, Rect } from "../wm/geometry";
import type { SnapZone } from "../wm/snap";
import * as wm from "../wm/windows";
import { loadGeometry, saveGeometry } from "./persistence";
import { useLeaving } from "./useLeaving";

type Action =
  | { type: "open"; id: string; bounds: Bounds }
  | { type: "focus" | "close" | "minimize"; id: string }
  | { type: "rect"; id: string; rect: Rect; bounds: Bounds }
  | { type: "snap"; id: string; zone: SnapZone; bounds: Bounds }
  | { type: "unsnap"; id: string; bounds: Bounds; rect?: Rect }
  | { type: "maximize"; id: string; bounds: Bounds }
  | { type: "relayout"; bounds: Bounds };

function reducer(state: wm.WmState, action: Action): wm.WmState {
  switch (action.type) {
    case "open": {
      const app = findApp(action.id);
      if (!app) return state;
      const { width, height, minWidth = 360, minHeight = 240 } = app.window;
      return wm.openWindow(state, action.id, {
        bounds: action.bounds,
        preferred: { w: width, h: height },
        min: { w: minWidth, h: minHeight },
        saved: loadGeometry()[action.id],
      });
    }
    case "focus": return wm.focusWindow(state, action.id);
    case "close": return wm.closeWindow(state, action.id);
    case "minimize": return wm.minimizeWindow(state, action.id);
    case "rect": return wm.setRect(state, action.id, action.rect, action.bounds);
    case "snap": return wm.snapWindow(state, action.id, action.zone, action.bounds);
    case "unsnap": return wm.unsnapWindow(state, action.id, action.bounds, action.rect);
    case "maximize": return wm.toggleMaximize(state, action.id, action.bounds);
    case "relayout": return wm.relayout(state, action.bounds);
  }
}

export type WindowManager = ReturnType<typeof useWindowManager>;

/**
 * Window state for the desktop plus the actions components call. `bounds` is the measured
 * workspace; geometry is saved in the browser a moment after it stops changing.
 */
export function useWindowManager(bounds: Bounds | null) {
  const [state, dispatch] = useReducer(reducer, wm.emptyWm);
  const stateRef = useRef(state);
  useEffect(() => {
    stateRef.current = state;
  }, [state]);

  useEffect(() => {
    if (bounds) dispatch({ type: "relayout", bounds });
  }, [bounds]);

  // Save geometry shortly after it stops changing (not on every pointer move of a drag).
  useEffect(() => {
    const timer = setTimeout(() => saveGeometry(state), 400);
    return () => clearTimeout(timer);
  }, [state]);

  // Close and minimize animate first; the state changes when the animation ends.
  const { leaving, start, cancel, settle } = useLeaving((id, kind) => {
    if (kind === "close") saveGeometry(stateRef.current);
    dispatch({ type: kind, id });
  });

  const actions = useMemo(() => {
    const b = () => bounds ?? { width: window.innerWidth, height: window.innerHeight };
    return {
      open: (id: string) => {
        cancel(id);
        dispatch({ type: "open", id, bounds: b() });
      },
      focus: (id: string) => {
        cancel(id);
        dispatch({ type: "focus", id });
      },
      close: (id: string) => start(id, "close"),
      minimize: (id: string) => start(id, "minimize"),
      /** Called by a window when its closing or minimizing animation ends. */
      settle,
      move: (id: string, rect: Rect) => dispatch({ type: "rect", id, rect, bounds: b() }),
      snap: (id: string, zone: SnapZone) => dispatch({ type: "snap", id, zone, bounds: b() }),
      unsnap: (id: string, rect?: Rect) => dispatch({ type: "unsnap", id, bounds: b(), rect }),
      toggleMaximize: (id: string) => dispatch({ type: "maximize", id, bounds: b() }),
    };
  }, [bounds, start, cancel, settle]);

  // Release focus and the Dock button immediately, while the outgoing frame is still visible.
  const interactive = leaving.size ? { ...state, windows: state.windows.filter((win) => !leaving.has(win.id)) } : state;
  return { state, top: wm.topWindow(interactive), leaving, ...actions };
}
