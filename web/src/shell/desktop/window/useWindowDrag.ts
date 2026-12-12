import { type PointerEvent, type RefObject, useCallback } from "react";
import type { Bounds, Rect } from "../../wm/geometry";
import { type SnapZone, unsnapRect, zoneAt } from "../../wm/snap";
import { type DragPreview, TOUCH_SCALE, barCellAt, barGeometry, barVisible } from "../../wm/snapBar";
import type { Win } from "../../wm/windows";
import type { WindowManager } from "../useWindowManager";
import type { DragMove } from "./pointerDrag";
import { startFrameDrag } from "./frameDrag";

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
      let bar = false;
      const touch = event.pointerType === "touch" || matchMedia("(pointer: coarse)").matches;
      const geometry = barGeometry(bounds, touch ? TOUCH_SCALE : 1);
      // The snap bar stays up while the pointer is still near it, so this tracks `bar` between moves.
      const previewOf = ({ clientX, clientY, altKey }: DragMove): DragPreview => {
        const x = clientX - origin.left;
        const y = clientY - origin.top;
        bar = !altKey && barVisible(y, bar, geometry);
        const cell = bar ? barCellAt(x, y, geometry) : null;
        const zone: SnapZone | null = altKey ? null : (cell?.zone ?? zoneAt(x, y, bounds));
        return { zone, bar, cell };
      };

      let shown: DragPreview | null = null;
      startFrameDrag(
        event, win, bounds,
        (move) => {
          const { dx, dy, clientX } = move;
          if (!started) {
            if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return null;
            started = true;
            if (win.zone && win.restore) {
              // Where the pointer pressed, not where it is now: the move below adds dx itself.
              start = unsnapRect(win.rect, win.restore, clientX - dx - origin.left);
              wm.unsnap(win.id, { ...start, x: start.x + dx, y: start.y + dy });
            }
          }
          const preview = previewOf(move);
          if (preview.zone !== (shown?.zone ?? null) || preview.bar !== Boolean(shown?.bar) || preview.cell !== (shown?.cell ?? null)) {
            shown = preview.bar || preview.zone ? preview : null;
            onPreview(shown);
          }
          return { ...start, x: start.x + dx, y: start.y + dy };
        },
        (rect, end) => {
          wm.move(win.id, rect);
          if (shown) onPreview(null);
          // The release decides: Alt pressed (or let go of the edge) since the last move counts.
          const zone = started && !end.cancelled ? previewOf(end).zone : null;
          if (zone) wm.snap(win.id, zone);
        },
      );
    },
    [win, wm, bounds, workspace, onPreview],
  );
}
