import { type PointerEvent as ReactPointerEvent, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { slotAt, slotWhileMoving } from "./reorder";

/** Pixels a finger travels before a press on an item becomes a drag. */
const THRESHOLD = 6;

/**
 * The items `el` is sorted among: every `[data-sort-group]` of its group inside the nearest
 * `[data-sort-root]` (they may sit on different pages), in `data-sort-index` order, or else
 * its parent's children.
 */
function sortSiblings(el: HTMLElement): HTMLElement[] {
  const group = el.dataset.sortGroup;
  const root = el.closest("[data-sort-root]");
  const found = group && root ? root.querySelectorAll(`[data-sort-group="${CSS.escape(group)}"]`) : (el.parentElement?.children ?? []);
  const items = [...found].filter((item): item is HTMLElement => item instanceof HTMLElement);
  return group ? items.sort((a, b) => Number(a.dataset.sortIndex) - Number(b.dataset.sortIndex)) : items;
}

/**
 * Drag to reorder the children of one list or grid. The held item follows the finger and the
 * others step aside (CSS `translate`, so nothing moves in the DOM and the pointer stays on its
 * element); on release `onMove(from, to)` commits the new order and the shifts are cleared in
 * the same frame. `dragging` is the index being held, for styling; `dragged()` tells a click
 * handler that the press it ends was a drag.
 */
export function useReorder(onMove: (from: number, to: number) => void) {
  const [dragging, setDragging] = useState<number | null>(null);
  const wasDrag = useRef(false);

  const begin = (from: number) => (event: ReactPointerEvent<HTMLElement>) => {
    if (event.button !== 0 || !event.isPrimary) return;
    const items = sortSiblings(event.currentTarget);
    const slots = items.map((item) => item.getBoundingClientRect());
    const { pointerId, clientX: x0, clientY: y0 } = event;
    let to = from;
    let started = false;
    wasDrag.current = false;

    const paint = (dx: number, dy: number) =>
      items.forEach((item, index) => {
        const own = slots[index];
        const slot = slots[slotWhileMoving(index, from, to)];
        if (!own || !slot) return;
        item.style.translate = index === from ? `${dx}px ${dy}px` : `${slot.left - own.left}px ${slot.top - own.top}px`;
      });
    const move = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      const [dx, dy] = [e.clientX - x0, e.clientY - y0];
      if (!started && Math.hypot(dx, dy) < THRESHOLD) return;
      if (!started) setDragging(from);
      started = true;
      wasDrag.current = true;
      to = slotAt(slots, e.clientX, e.clientY);
      paint(dx, dy);
    };
    const end = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      // Commit and drop the transition attribute first, then clear the shifts: the items are
      // already in their new places, so they must not animate back from the old offsets.
      flushSync(() => {
        if (started && e.type === "pointerup" && to !== from) onMove(from, to);
        setDragging(null);
      });
      for (const item of items) item.style.translate = "";
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  };

  return { dragging, begin, dragged: () => wasDrag.current };
}
