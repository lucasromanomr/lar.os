import type { PointerEvent } from "react";
import { type Bounds, type Edge, resizeRect } from "../../wm/geometry";
import type { Win } from "../../wm/windows";
import type { WindowManager } from "../useWindowManager";
import styles from "./Window.module.css";
import { startFrameDrag } from "./frameDrag";

const EDGES: Edge[] = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];

/** Invisible strips on the four sides and four corners that resize the window. */
export function ResizeHandles({ win, wm, bounds }: { win: Win; wm: WindowManager; bounds: Bounds }) {
  const begin = (edge: Edge) => (event: PointerEvent<HTMLElement>) => {
    wm.focus(win.id);
    startFrameDrag(
      event, win, bounds,
      ({ dx, dy }) => resizeRect(win.rect, edge, dx, dy, win.min),
      (rect) => wm.move(win.id, rect),
    );
  };
  return EDGES.map((edge) => (
    <div key={edge} className={styles.handle} data-edge={edge} onPointerDown={begin(edge)} aria-hidden="true" />
  ));
}
