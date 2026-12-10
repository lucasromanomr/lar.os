import { type PointerEvent, type RefObject, useCallback } from "react";
import type { Bounds, Rect } from "../../wm/geometry";
import { type SnapZone, unsnapRect, zoneAt } from "../../wm/snap";
import { type DragPreview, TOUCH_SCALE, barCellAt, barGeometry, barVisible } from "../../wm/snapBar";
import type { Win } from "../../wm/windows";
import type { WindowManager } from "../useWindowManager";
import { startPointerDrag } from "./pointerDrag";

/** Pixels the pointer must travel before a press on the title bar becomes a drag. */
const DRAG_THRESHOLD = 4;

type Options = {
  win: Win;
  wm: WindowManager;
  bounds: Bounds;
  workspace: RefObject<HTMLElement | null>;
  /** Shows or hides the snap bar and the translucent preview of the zone the window would snap into. */
  onPreview: (preview: DragPreview | null) => void;
};

/**
 * Title-bar dragging: moves the window, un-snaps it when it was snapped, and snaps it into the
 * zone under the pointer on release (hold Alt/Option to drop it anywhere). Near the top of the
 * screen the snap bar appears; dropping on one of its parts snaps into that zone.
 */
export function useWindowDrag({ win, wm, bounds, workspace, onPreview }: Options) {
  return useCallback(
    (event: PointerEvent<HTMLElement>) => {
      if ((event.target as HTMLElement).closest("button")) return;
      wm.focus(win.id);
      const origin = workspace.current?.getBoundingClientRect() ?? { left: 0, top: 0 };
      let start: Rect = win.rect;
      let started = false;
      let zone: SnapZone | null = null;
      let bar = false;
      const touch = event.pointerType === "touch" || matchMedia("(pointer: coarse)").matches;
      const geometry = barGeometry(bounds, touch ? TOUCH_SCALE : 1);

      startPointerDrag(
        event,
        ({ dx, dy, clientX, clientY, altKey }) => {
          if (!started) {
            if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
            started = true;
            if (win.zone && win.restore) {
              start = unsnapRect(win.rect, win.restore, clientX - origin.left);
              wm.unsnap(win.id, start);
            }
          }
          wm.move(win.id, { ...start, x: start.x + dx, y: start.y + dy });
          const x = clientX - origin.left;
          const y = clientY - origin.top;
          bar = !altKey && barVisible(y, bar, geometry);
          const cell = bar ? barCellAt(x, y, geometry) : null;
          zone = altKey ? null : (cell?.zone ?? zoneAt(x, y, bounds));
          onPreview({ zone, bar, cell });
        },
        () => {
          onPreview(null);
          if (started && zone) wm.snap(win.id, zone);
        },
      );
    },
    [win, wm, bounds, workspace, onPreview],
  );
}
