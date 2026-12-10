import { Maximize2, Minimize2, Minus, X } from "lucide-react";
import { type PointerEvent, type ReactNode, useEffect, useId, useRef } from "react";
import { t } from "../i18n";
import type { AppDef } from "./apps";
import { AppIcon } from "./apps";
import { type Bounds, type Edge, type Rect, type Win, resizeRect } from "./windows";

type Props = {
  win: Win;
  app: AppDef;
  bounds: Bounds;
  focused: boolean;
  /** Changes when the desktop wants keyboard focus moved into this window. */
  focusToken: number;
  onFocus: () => void;
  onRect: (rect: Rect) => void;
  onCommit: () => void;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
  children: ReactNode;
};

const EDGES: Edge[] = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];

/** Pointer drag that reports the offset from where it started. */
function startDrag(event: PointerEvent<HTMLElement>, onDelta: (dx: number, dy: number) => void, onEnd: () => void) {
  if (event.button !== 0) return;
  event.preventDefault();
  const target = event.currentTarget;
  const { pointerId, clientX, clientY } = event;
  target.setPointerCapture(pointerId);
  const move = (e: globalThis.PointerEvent) => onDelta(e.clientX - clientX, e.clientY - clientY);
  const end = () => {
    target.removeEventListener("pointermove", move);
    target.removeEventListener("pointerup", end);
    target.removeEventListener("pointercancel", end);
    onEnd();
  };
  target.addEventListener("pointermove", move);
  target.addEventListener("pointerup", end);
  target.addEventListener("pointercancel", end);
}

export function Window(props: Props) {
  const { win, app, bounds, focused, focusToken } = props;
  const titleId = useId();
  const ref = useRef<HTMLElement>(null);

  useEffect(() => {
    if (focusToken > 0) ref.current?.focus();
  }, [focusToken]);

  const rect: Rect = win.maximized ? { x: 0, y: 0, w: bounds.width, h: bounds.height } : win;

  const dragTitle = (event: PointerEvent<HTMLElement>) => {
    if (win.maximized || (event.target as HTMLElement).closest("button")) return;
    const start: Rect = { x: win.x, y: win.y, w: win.w, h: win.h };
    startDrag(event, (dx, dy) => props.onRect({ ...start, x: start.x + dx, y: start.y + dy }), props.onCommit);
  };

  const dragEdge = (edge: Edge) => (event: PointerEvent<HTMLElement>) => {
    const start: Rect = { x: win.x, y: win.y, w: win.w, h: win.h };
    startDrag(event, (dx, dy) => props.onRect(resizeRect(start, edge, dx, dy)), props.onCommit);
  };

  return (
    <section
      ref={ref}
      className={`window${focused ? " is-focused" : ""}${win.maximized ? " is-maximized" : ""}`}
      role="dialog"
      aria-labelledby={titleId}
      tabIndex={-1}
      hidden={win.minimized}
      style={{ left: rect.x, top: rect.y, width: rect.w, height: rect.h, zIndex: win.z }}
      onPointerDownCapture={props.onFocus}
      onFocusCapture={props.onFocus}
    >
      <header className="window-bar" onPointerDown={dragTitle} onDoubleClick={props.onToggleMaximize}>
        <AppIcon app={app} />
        <h2 id={titleId} className="window-title">
          {t(app.titleKey)}
        </h2>
        <div className="window-actions">
          <button type="button" className="win-btn" aria-label={t("window.minimize")} onClick={props.onMinimize}>
            <Minus aria-hidden="true" />
          </button>
          <button
            type="button"
            className="win-btn"
            aria-label={t(win.maximized ? "window.restore" : "window.maximize")}
            onClick={props.onToggleMaximize}
          >
            {win.maximized ? <Minimize2 aria-hidden="true" /> : <Maximize2 aria-hidden="true" />}
          </button>
          <button type="button" className="win-btn win-close" aria-label={t("window.close")} onClick={props.onClose}>
            <X aria-hidden="true" />
          </button>
        </div>
      </header>
      <div className="window-body">{props.children}</div>
      {!win.maximized &&
        EDGES.map((edge) => (
          <div key={edge} className={`resize resize-${edge}`} onPointerDown={dragEdge(edge)} aria-hidden="true" />
        ))}
    </section>
  );
}
