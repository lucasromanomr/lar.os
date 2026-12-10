import { type PointerEvent, useRef } from "react";

/** Width of the strip along the left edge where a back swipe can start. */
const EDGE = 24;
/** Horizontal distance that counts as a back swipe. */
const DISTANCE = 80;

/** iOS-style back gesture: a touch that starts at the left edge and moves right. */
export function useEdgeSwipe(onBack: () => void) {
  const start = useRef<{ x: number; y: number } | null>(null);
  return {
    onPointerDown: (event: PointerEvent) => {
      start.current = event.pointerType === "touch" && event.clientX <= EDGE ? { x: event.clientX, y: event.clientY } : null;
    },
    onPointerUp: (event: PointerEvent) => {
      const from = start.current;
      start.current = null;
      if (!from) return;
      const dx = event.clientX - from.x;
      if (dx >= DISTANCE && Math.abs(event.clientY - from.y) < dx) onBack();
    },
  };
}
