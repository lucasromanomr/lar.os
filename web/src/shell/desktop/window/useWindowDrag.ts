import { type PointerEvent, type RefObject, useCallback } from "react";
import type { Bounds, Rect } from "../../wm/geometry";
import { type SnapZone, unsnapRect, zoneAt } from "../../wm/snap";
import type { Win } from "../../wm/windows";
import type { WindowManager } from "../useWindowManager";
import { type DragMove, startPointerDrag } from "./pointerDrag";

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
      const zoneOf = ({ clientX, clientY, altKey }: DragMove) =>
        altKey ? null : zoneAt(clientX - origin.left, clientY - origin.top, bounds);

      startPointerDrag(
        event,
        (move) => {
          const { dx, dy, clientX } = move;
          if (!started) {
            if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
            started = true;
            if (win.zone && win.restore) {
              // Where the pointer pressed, not where it is now: the move below adds dx itself.
              start = unsnapRect(win.rect, win.restore, clientX - dx - origin.left);
              wm.unsnap(win.id, start);
            }
          }
          wm.move(win.id, { ...start, x: start.x + dx, y: start.y + dy });
          onPreview(zoneOf(move));
        },
        (end) => {
          onPreview(null);
          // The release decides: Alt pressed (or let go of the edge) since the last move counts.
          const zone = started && !end.cancelled ? zoneOf(end) : null;
          if (zone) wm.snap(win.id, zone);
        },
      );
    },
    [win, wm, bounds, workspace, onPreview],
  );
}
