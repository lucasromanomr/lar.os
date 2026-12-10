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

export type ReorderOptions = {
  /** The finger rests at a screen edge: show the page that way; true when it did. */
  onEdge?: (direction: -1 | 1) => boolean;
  /** At release: whether the item was dropped somewhere that is not a slot (an empty new page). */
  droppedElsewhere?: () => boolean;
  onDropElsewhere?: (from: number) => void;
};

/** Distance from a screen edge, a wait there, and the time a page takes to slide by. */
const EDGE = 28;
const EDGE_WAIT = 450;
const PAGE_SLIDE = 380;

type Box = { left: number; top: number; right: number; bottom: number };

/**
 * Drag to reorder the children of one list or grid. The held item follows the finger and the
 * others step aside (CSS `translate`, so nothing moves in the DOM and the pointer stays on its
 * element); on release `onMove(from, to)` commits the new order and the shifts are cleared in
 * the same frame. `dragging` is the index being held, for styling; `dragged()` tells a click
 * handler that the press it ends was a drag. With `onEdge`, holding the item at a screen edge
 * turns the page, and the slots are measured again once it has slid by.
 */
export function useReorder(onMove: (from: number, to: number) => void, options: ReorderOptions = {}) {
  const [dragging, setDragging] = useState<number | null>(null);
  const wasDrag = useRef(false);

  const begin = (from: number) => (event: ReactPointerEvent<HTMLElement>) => {
    if (event.button !== 0 || !event.isPrimary) return;
    const items = sortSiblings(event.currentTarget);
    const offsets = items.map(() => [0, 0] as [number, number]);
    // Where each item sits without its shift; measured again after a page slides by.
    const measure = (): Box[] =>
      items.map((item, i) => {
        const r = item.getBoundingClientRect();
        const [ox, oy] = offsets[i] ?? [0, 0];
        return { left: r.left - ox, top: r.top - oy, right: r.right - ox, bottom: r.bottom - oy };
      });
    let slots = measure();
    const { pointerId, clientX: x0, clientY: y0 } = event;
    // The finger keeps the same spot on the item wherever its slot moves to.
    const grab = [x0 - (slots[from]?.left ?? x0), y0 - (slots[from]?.top ?? y0)] as const;
    let pointer = [x0, y0];
    let to = from;
    let started = false;
    let edgeTimer = 0;
    let ended = false;
    wasDrag.current = false;

    const paint = () =>
      items.forEach((item, index) => {
        const own = slots[index];
        const slot = slots[slotWhileMoving(index, from, to)];
        if (!own || !slot) return;
        const shift: [number, number] = index === from ? [(pointer[0] ?? 0) - grab[0] - own.left, (pointer[1] ?? 0) - grab[1] - own.top] : [slot.left - own.left, slot.top - own.top];
        offsets[index] = shift;
        item.style.translate = `${shift[0]}px ${shift[1]}px`;
      });
    const watchEdge = (x: number) => {
      const direction = x < EDGE ? -1 : x > window.innerWidth - EDGE ? 1 : 0;
      if (direction === 0 || !options.onEdge) {
        window.clearTimeout(edgeTimer);
        edgeTimer = 0;
        return;
      }
      if (edgeTimer) return;
      edgeTimer = window.setTimeout(() => {
        edgeTimer = 0;
        if (!options.onEdge?.(direction)) return;
        window.setTimeout(() => {
          if (ended) return;
          slots = measure();
          paint();
          // Still resting at the edge: keep turning pages, as far as the spare one.
          watchEdge(pointer[0] ?? 0);
        }, PAGE_SLIDE);
      }, EDGE_WAIT);
    };
    const move = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      if (!started && Math.hypot(e.clientX - x0, e.clientY - y0) < THRESHOLD) return;
      if (!started) setDragging(from);
      started = true;
      wasDrag.current = true;
      pointer = [e.clientX, e.clientY];
      to = slotAt(slots, e.clientX, e.clientY);
      paint();
      watchEdge(e.clientX);
    };
    const end = (e: PointerEvent) => {
      if (e.pointerId !== pointerId) return;
      ended = true;
      window.clearTimeout(edgeTimer);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      const dropped = started && e.type === "pointerup";
      const elsewhere = dropped && (options.droppedElsewhere?.() ?? false);
      // Commit and drop the transition attribute first, then clear the shifts: the items are
      // already in their new places, so they must not animate back from the old offsets.
      flushSync(() => {
        if (elsewhere) options.onDropElsewhere?.(from);
        else if (dropped && to !== from) onMove(from, to);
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
