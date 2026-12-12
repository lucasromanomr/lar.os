import { type RefObject, useEffect, useRef } from "react";

/** How far (px) a finger must travel down before the pull counts. */
export const PULL_PX = 64;

/** Whether a move from the start point is a downward pull: far enough and mostly vertical. */
export function isPullDown(dx: number, dy: number): boolean {
  return dy >= PULL_PX && Math.abs(dx) * 2 < dy;
}

/**
 * Calls `onPull` when a finger drags down across `ref` (the home screen's swipe down to search).
 * Mouse and pen are ignored; `enabled` is read at each move, so starting home editing halfway
 * through a gesture cancels it. One pull fires once until the finger lifts.
 */
export function usePullDown(ref: RefObject<HTMLElement | null>, enabled: () => boolean, onPull: () => void): void {
  const latest = useRef({ enabled, onPull });
  useEffect(() => {
    latest.current = { enabled, onPull };
  });
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    let start: { x: number; y: number; id: number } | null = null;
    const down = (event: PointerEvent) => {
      start = null;
      if (event.pointerType !== "touch" || !event.isPrimary) return;
      const page = event.target instanceof Element ? event.target.closest("[data-home-page]") : null;
      // On a short screen the same gesture scrolls the page to its top.
      if (page && page.scrollHeight > page.clientHeight) return;
      start = { x: event.clientX, y: event.clientY, id: event.pointerId };
    };
    const move = (event: PointerEvent) => {
      if (!start || event.pointerId !== start.id) return;
      if (!latest.current.enabled()) return void (start = null);
      if (!isPullDown(event.clientX - start.x, event.clientY - start.y)) return;
      start = null;
      latest.current.onPull();
    };
    const end = () => void (start = null);
    element.addEventListener("pointerdown", down);
    element.addEventListener("pointermove", move);
    element.addEventListener("pointerup", end);
    element.addEventListener("pointercancel", end);
    return () => {
      element.removeEventListener("pointerdown", down);
      element.removeEventListener("pointermove", move);
      element.removeEventListener("pointerup", end);
      element.removeEventListener("pointercancel", end);
    };
  }, [ref]);
}
