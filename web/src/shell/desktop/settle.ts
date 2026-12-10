// A dropped icon or widget glides from where it was let go into its cell, by the shortest
// path. Without this, the element jumped back to its old cell when the drag offset was
// cleared and then flew to the new one.
import { useLayoutEffect, useRef } from "react";
import { animationsEnabled } from "@/design";

const SETTLE_MS = 220;

/** Animates `el` from the screen spot `from` (its rect when released) to where it is now. */
export function settleInto(el: HTMLElement, from: { left: number; top: number }): void {
  const now = el.getBoundingClientRect();
  const dx = from.left - now.left;
  const dy = from.top - now.top;
  if ((dx === 0 && dy === 0) || !animationsEnabled() || typeof el.animate !== "function") return;
  el.animate([{ translate: `${dx}px ${dy}px` }, { translate: "0 0" }], { duration: SETTLE_MS, easing: "cubic-bezier(0.2, 0.9, 0.3, 1)" });
}

/**
 * Remembers where dragged elements were released and settles them after the next render.
 * Elements are found inside `layer` by `data-settle="<id>"`.
 */
export function useSettle<T extends HTMLElement>() {
  const layer = useRef<T>(null);
  const pending = useRef(new Map<string, DOMRect>());
  useLayoutEffect(() => {
    if (pending.current.size === 0) return;
    for (const [id, from] of pending.current) {
      const el = layer.current?.querySelector<HTMLElement>(`[data-settle="${CSS.escape(id)}"]`);
      if (el) settleInto(el, from);
    }
    pending.current.clear();
  });
  const release = (id: string, el: Element) => {
    pending.current.set(id, el.getBoundingClientRect());
  };
  return { layer, release };
}
