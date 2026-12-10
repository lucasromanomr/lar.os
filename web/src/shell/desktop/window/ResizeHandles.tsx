import type { PointerEvent } from "react";
import { type Edge, type Rect, resizeRect } from "../../wm/geometry";
import type { Win } from "../../wm/windows";
import type { WindowManager } from "../useWindowManager";
import styles from "./Window.module.css";
import { startPointerDrag } from "./pointerDrag";

const EDGES: Edge[] = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];

/** Invisible strips on the four sides and four corners that resize the window. */
export function ResizeHandles({ win, wm }: { win: Win; wm: WindowManager }) {
  const begin = (edge: Edge) => (event: PointerEvent<HTMLElement>) => {
    wm.focus(win.id);
    const start: Rect = win.rect;
    startPointerDrag(
      event,
      ({ dx, dy }) => wm.move(win.id, resizeRect(start, edge, dx, dy, win.min)),
      () => {},
    );
  };
  return EDGES.map((edge) => (
    <div key={edge} className={styles.handle} data-edge={edge} onPointerDown={begin(edge)} aria-hidden="true" />
  ));
}
