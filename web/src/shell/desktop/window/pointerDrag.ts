import type { PointerEvent as ReactPointerEvent } from "react";

export type DragMove = {
  dx: number;
  dy: number;
  clientX: number;
  clientY: number;
  altKey: boolean;
  /** Only on the end callback: the browser cancelled the gesture (its coordinates mean nothing). */
  cancelled?: boolean;
};

/**
 * Follows a primary-button pointer drag started on `event.currentTarget` and reports the
 * offset from the start point. Pointer capture keeps events coming when the pointer leaves
 * the element.
 */
export function startPointerDrag(
  event: ReactPointerEvent<HTMLElement>,
  onMove: (move: DragMove) => void,
  onEnd: (move: DragMove) => void,
): void {
  if (event.button !== 0) return;
  event.preventDefault();
  const target = event.currentTarget;
  const { pointerId, clientX: x0, clientY: y0 } = event;
  target.setPointerCapture(pointerId);
  const toMove = (e: PointerEvent): DragMove => ({
    dx: e.clientX - x0,
    dy: e.clientY - y0,
    clientX: e.clientX,
    clientY: e.clientY,
    altKey: e.altKey,
  });
  const move = (e: PointerEvent) => { if (e.pointerId === pointerId) onMove(toMove(e)); };
  const end = (e: PointerEvent) => {
    if (e.pointerId !== pointerId) return;
    target.removeEventListener("lostpointercapture", end);
    target.removeEventListener("pointermove", move);
    target.removeEventListener("pointerup", end);
    target.removeEventListener("pointercancel", end);
    onEnd({ ...toMove(e), cancelled: e.type !== "pointerup" });
  };
  target.addEventListener("pointermove", move);
  target.addEventListener("pointerup", end);
  target.addEventListener("pointercancel", end);
  target.addEventListener("lostpointercapture", end);
}
