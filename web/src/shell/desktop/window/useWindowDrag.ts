import { type PointerEvent, type RefObject, useCallback } from "react";
import type { Bounds, Rect } from "../../wm/geometry";
import { type SnapZone, unsnapRect, zoneAt } from "../../wm/snap";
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
  /** Shows or hides the translucent preview of the zone the window would snap into. */
  onPreview: (zone: SnapZone | null) => void;
};

/**
 * Title-bar dragging: moves the window, un-snaps it when it was snapped, and snaps it into the
 * zone under the pointer on release (hold Alt/Option to drop it anywhere).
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
          zone = altKey ? null : zoneAt(clientX - origin.left, clientY - origin.top, bounds);
          onPreview(zone);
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
