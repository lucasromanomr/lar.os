import type { PointerEvent } from "react";
import { type Bounds, type Rect, clampRect, sameRect } from "../../wm/geometry";
import type { Win } from "../../wm/windows";
import { stopFlight } from "./frameMotion";
import { type DragMove, startPointerDrag } from "./pointerDrag";

/**
 * Preview only this frame. Pointer events can arrive faster than the display, and neither
 * the Dock nor other apps need to render again until we commit the final rectangle.
 */
export function startFrameDrag(
  event: PointerEvent<HTMLElement>,
  win: Win,
  bounds: Bounds,
  project: (move: DragMove) => Rect | null,
  commit: (rect: Rect, end: DragMove) => void,
) {
  const frame = event.currentTarget.closest<HTMLElement>("[data-window]");
  if (!frame || event.button !== 0 || !event.isPrimary) return;
  let pending: DragMove | undefined;
  let tick = 0;
  let last: Rect | undefined;
  function paint(move: DragMove) {
    const rect = project(move);
    if (!rect || !frame) return;
    const next = clampRect(rect, bounds, win.min);
    if (last && sameRect(next, last)) return;
    if (!last) {
      stopFlight(frame);
      frame.dataset.adjusting = "";
    }
    const before = last ?? win.rect;
    if (before.x !== next.x || before.y !== next.y) frame.style.translate = `${next.x}px ${next.y}px`;
    if (before.w !== next.w) frame.style.width = `${next.w}px`;
    if (before.h !== next.h) frame.style.height = `${next.h}px`;
    last = next;
  }
  startPointerDrag(event, (move) => {
    pending = move;
    if (!tick) tick = requestAnimationFrame(() => {
      tick = 0;
      if (pending && frame.isConnected) paint(pending);
      pending = undefined;
    });
  }, (end) => {
    cancelAnimationFrame(tick);
    if (!frame.isConnected) return;
    // A release may precede the queued frame, and cancellation coordinates are meaningless.
    const final = end.cancelled ? pending : end;
    if (final && (pending || last)) paint(final);
    if (!last) return;
    delete frame.dataset.adjusting;
    commit(last, end);
  });
}
