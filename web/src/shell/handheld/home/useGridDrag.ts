import { type PointerEvent as ReactPointerEvent, type RefObject, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { settleInto } from "../../desktop/settle";
import type { Pin, Pins } from "./homeLayout";
import { type Spot, dropAt } from "./pages";

/** What a drag needs from the pager: turn the page, the cell under a point, and where items show now. */
export type GridControl = {
  flip: (direction: -1 | 1) => boolean;
  /** The cell whose top-left is nearest to the screen point, on the page in view, for an item of `w` x `h`. */
  cellAt: (x: number, y: number, w: number, h: number) => Pin | null;
  spots: () => Spot[];
};

/** Pixels a finger travels before a press becomes a drag. */
const THRESHOLD = 6;
/** Distance from a screen edge, a wait there, and the time a page takes to slide by. */
const EDGE = 28;
const EDGE_WAIT = 450;
const PAGE_SLIDE = 380;

const same = (a: Pin | null, b: Pin | null) => a?.page === b?.page && a?.col === b?.col && a?.row === b?.row;

/**
 * Free placement on the home screen grid: the held item follows the finger, the cell it would
 * land in is outlined, and on release it lands exactly there (other items keep their cells; one
 * it lands on takes the cell it left). Holding it at a screen edge turns the page, again and
 * again while the finger stays. `dragged()` tells a click handler that the press was a drag.
 */
export function useGridDrag(control: RefObject<GridControl | null>, onDrop: (pins: Pins) => void) {
  const [dragging, setDragging] = useState<string | null>(null);
  const [target, setTarget] = useState<(Pin & { w: number; h: number }) | null>(null);
  const wasDrag = useRef(false);

  const begin = (id: string) => (event: ReactPointerEvent<HTMLElement>) => {
    if (event.button !== 0 || !event.isPrimary) return;
    const el = event.currentTarget;
    const { pointerId, clientX: x0, clientY: y0 } = event;
    const start = el.getBoundingClientRect();
    const grab = [x0 - start.left, y0 - start.top] as const;
    const size = control.current?.spots().find((spot) => spot.id === id) ?? { w: 1, h: 1 };
    let pointer = [x0, y0];
    let shift = [0, 0];
    let cell: Pin | null = null;
    let started = false;
    let ended = false;
    let frame = 0;
    let edgeTimer = 0;
    wasDrag.current = false;

    const paint = () => {
      const r = el.getBoundingClientRect();
      const left = (pointer[0] ?? 0) - grab[0];
      const top = (pointer[1] ?? 0) - grab[1];
      shift = [left - (r.left - (shift[0] ?? 0)), top - (r.top - (shift[1] ?? 0))];
      el.style.translate = `${shift[0]}px ${shift[1]}px`;
      const next = control.current?.cellAt(left, top, size.w, size.h) ?? null;
      if (!same(next, cell)) {
        cell = next;
        setTarget(next && { ...next, w: size.w, h: size.h });
      }
      frame = requestAnimationFrame(paint);
    };
    const watchEdge = () => {
      const x = pointer[0] ?? 0;
      const direction = x < EDGE ? -1 : x > window.innerWidth - EDGE ? 1 : 0;
      if (direction === 0) {
        window.clearTimeout(edgeTimer);
        edgeTimer = 0;
        return;
      }
      if (edgeTimer) return;
      edgeTimer = window.setTimeout(() => {
        edgeTimer = 0;
        if (ended || !control.current?.flip(direction)) return;
        // Still resting at the edge once the page has slid by: keep turning.
        window.setTimeout(() => !ended && watchEdge(), PAGE_SLIDE);
      }, EDGE_WAIT);
    };
    const move = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      if (!started && Math.hypot(e.clientX - x0, e.clientY - y0) < THRESHOLD) return;
      pointer = [e.clientX, e.clientY];
      if (!started) {
        started = true;
        wasDrag.current = true;
        setDragging(id);
        frame = requestAnimationFrame(paint);
      }
      watchEdge();
    };
    const end = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      ended = true;
      cancelAnimationFrame(frame);
      window.clearTimeout(edgeTimer);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      const released = el.getBoundingClientRect();
      const spots = control.current?.spots() ?? [];
      flushSync(() => {
        if (started && e.type === "pointerup" && cell) onDrop(dropAt(spots, id, cell));
        setDragging(null);
        setTarget(null);
      });
      el.style.translate = "";
      if (!started) return;
      // The item may now sit on another page, in a new element: glide it in from where it was let go.
      const landed = document.querySelector<HTMLElement>(`[data-home-item="${CSS.escape(id)}"]`);
      if (landed) settleInto(landed, released);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  };

  return { dragging, target, begin, dragged: () => wasDrag.current };
}
