import {
  type CSSProperties,
  type PointerEvent,
  Suspense,
  forwardRef,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { t } from "../i18n";
import type { AppDef } from "./apps";
import { type WindowApi, WindowContext } from "./context";
import {
  type Bounds,
  type Edge,
  type Point,
  type Rect,
  type SnapZone,
  type Tile,
  resizeRect,
  snapZoneAt,
  unsnapRect,
} from "./geometry";
import type { Win } from "./windows";

export type WindowHandle = { element: () => HTMLElement | null };

type Props = {
  win: Win;
  app: AppDef;
  /** Where the window is drawn now (its snap zone or its free geometry). */
  rect: Rect;
  /** The whole workspace below the menu bar, for snap detection. */
  screen: Bounds;
  /** Distance from the viewport top to the workspace (the menu bar height). */
  top: number;
  focused: boolean;
  /** Set while Mission Control shows this window as a tile. */
  tile: Tile | null;
  focusToken: number;
  arg: WindowApi["arg"];
  onFocus: () => void;
  onMove: (rect: Rect) => void;
  onPreview: (zone: SnapZone | null) => void;
  onSnap: (zone: SnapZone) => void;
  onCommit: () => void;
  onMinimize: () => void;
  onZoom: () => void;
  onClose: () => void;
  onTitle: (title: string | null) => void;
  openApp: (id: string, arg?: string) => void;
  signOut: () => void;
  onMissionPick: () => void;
};

const EDGES: Edge[] = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];

/** Follows a captured pointer until release. */
function track(
  event: PointerEvent<HTMLElement>,
  onMove: (e: globalThis.PointerEvent) => void,
  onEnd: (e: globalThis.PointerEvent) => void,
) {
  const target = event.currentTarget;
  const { pointerId } = event;
  target.setPointerCapture(pointerId);
  const end = (e: globalThis.PointerEvent) => {
    target.removeEventListener("pointermove", onMove);
    target.removeEventListener("pointerup", end);
    target.removeEventListener("pointercancel", end);
    if (target.hasPointerCapture(pointerId)) target.releasePointerCapture(pointerId);
    onEnd(e);
  };
  target.addEventListener("pointermove", onMove);
  target.addEventListener("pointerup", end);
  target.addEventListener("pointercancel", end);
}

export const Window = forwardRef<WindowHandle, Props>(function Window(props, handle) {
  const { win, app, rect, focused, tile, focusToken } = props;
  const ref = useRef<HTMLElement>(null);
  const dragging = useRef(false);
  const [animating, setAnimating] = useState(false);
  const [interacting, setInteracting] = useState(false);
  const prevSnap = useRef(win.snap);
  const prevTile = useRef(tile !== null);
  const live = useRef(props);
  live.current = props;

  useImperativeHandle(handle, () => ({ element: () => ref.current }), []);

  useEffect(() => {
    if (focusToken > 0) ref.current?.focus({ preventScroll: true });
  }, [focusToken]);

  // Spring into a new snap zone or Mission Control tile, but never while the pointer drives it.
  useLayoutEffect(() => {
    const changed = prevSnap.current !== win.snap || prevTile.current !== (tile !== null);
    prevSnap.current = win.snap;
    prevTile.current = tile !== null;
    if (!changed || dragging.current) return;
    setAnimating(true);
    const timer = setTimeout(() => setAnimating(false), 650);
    return () => clearTimeout(timer);
  }, [win.snap, tile]);

  const beginDrag = (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0 || live.current.tile) return;
    event.preventDefault();
    const { screen, top, win: current } = live.current;
    const shown = live.current.rect;
    const free: Rect = { x: current.x, y: current.y, w: current.w, h: current.h };
    const startPointer: Point = { x: event.clientX, y: event.clientY - top };
    let start = shown;
    let snapped = current.snap !== null;
    let moved = false;
    let zone: SnapZone | null = null;
    dragging.current = true;
    setInteracting(true);

    track(
      event,
      (e) => {
        const dx = e.clientX - event.clientX;
        const dy = e.clientY - event.clientY;
        if (!moved && Math.hypot(dx, dy) < 3) return;
        moved = true;
        if (snapped) {
          start = unsnapRect(shown, free, startPointer);
          snapped = false;
        }
        live.current.onMove({ ...start, x: start.x + dx, y: start.y + dy });
        const next = e.altKey ? null : snapZoneAt({ x: e.clientX, y: e.clientY - top }, screen);
        if (next !== zone) {
          zone = next;
          live.current.onPreview(zone);
        }
      },
      () => {
        dragging.current = false;
        setInteracting(false);
        live.current.onPreview(null);
        if (zone) live.current.onSnap(zone);
        else if (moved) live.current.onCommit();
      },
    );
  };

  const beginResize = (edge: Edge) => (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    const start = live.current.rect;
    dragging.current = true;
    setInteracting(true);
    track(
      event,
      (e) => live.current.onMove(resizeRect(start, edge, e.clientX - event.clientX, e.clientY - event.clientY, app.min)),
      () => {
        dragging.current = false;
        setInteracting(false);
        live.current.onCommit();
      },
    );
  };

  const api = useMemo<WindowApi>(
    () => ({
      mode: "desktop",
      focused,
      beginDrag,
      toggleZoom: () => app.resizable && live.current.onZoom(),
      setTitle: (title) => live.current.onTitle(title),
      setBack: () => {},
      openApp: (id, arg) => live.current.openApp(id, arg),
      signOut: () => live.current.signOut(),
      arg: props.arg,
    }),
    // beginDrag reads everything through `live`, so it can stay stable.
    [focused, app, props.arg],
  );

  const style: CSSProperties = tile
    ? { transform: `translate(${tile.x}px, ${tile.y}px) scale(${tile.scale})`, width: rect.w, height: rect.h, zIndex: win.z }
    : { transform: `translate(${rect.x}px, ${rect.y}px)`, width: rect.w, height: rect.h, zIndex: win.z };

  const classes = [
    "window",
    "sq-shadow",
    focused && "is-focused",
    win.snap && "is-snapped",
    animating && "is-animating",
    interacting && "is-interacting",
    tile && "is-tile",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <section
      ref={ref}
      className={classes}
      role="dialog"
      aria-label={t(app.titleKey)}
      tabIndex={-1}
      hidden={win.minimized}
      data-window={win.id}
      style={style}
      onPointerDownCapture={(e) => {
        if (tile) {
          e.preventDefault();
          e.stopPropagation();
          props.onMissionPick();
        } else {
          props.onFocus();
        }
      }}
      onFocusCapture={() => !tile && props.onFocus()}
    >
      <div className="window-frame sq sq-masked-shadow">
        <div className="traffic" data-no-drag>
          <button type="button" className="traffic-btn is-close" aria-label={t("window.close")} onClick={props.onClose}>
            <svg viewBox="0 0 12 12" aria-hidden="true">
              <path d="M3.5 3.5l5 5M8.5 3.5l-5 5" />
            </svg>
          </button>
          <button type="button" className="traffic-btn is-minimize" aria-label={t("window.minimize")} onClick={props.onMinimize}>
            <svg viewBox="0 0 12 12" aria-hidden="true">
              <path d="M2.8 6h6.4" />
            </svg>
          </button>
          <button
            type="button"
            className="traffic-btn is-zoom"
            aria-label={t(win.snap === "fill" ? "window.restore" : "window.zoom")}
            disabled={!app.resizable}
            onClick={props.onZoom}
          >
            <svg viewBox="0 0 12 12" aria-hidden="true">
              <path className="fill" d="M3.4 4.6v4h4zM8.6 7.4v-4h-4z" />
            </svg>
          </button>
        </div>
        <WindowContext.Provider value={api}>
          <div className="window-content">
            <Suspense fallback={<div className="window-loading" />}>
              <app.Component />
            </Suspense>
          </div>
        </WindowContext.Provider>
      </div>
      {app.resizable &&
        !tile &&
        EDGES.map((edge) => (
          <div key={edge} className={`resize resize-${edge}`} onPointerDown={beginResize(edge)} aria-hidden="true" />
        ))}
    </section>
  );
});
