import { type PointerEvent, useRef, useState } from "react";
import { dropOnDock, hoverDock } from "../dock/dockDrop";
import { startPointerDrag } from "../window/pointerDrag";

/** Pixels the pointer must travel before a press becomes a drag. */
const DRAG_THRESHOLD = 6;

export type Carry = { id: string; x: number; y: number };

/**
 * Dragging an app out of the launcher toward the Dock: while carried, the launcher fades so
 * the Dock shows, the icon follows the pointer and the Dock lights up under it. Dropped on the
 * Dock the app goes in at that place and the launcher closes; anywhere else nothing changes.
 * `dragged()` tells the click that ends a drag not to open the app.
 */
export function useCarryToDock(onDropped: () => void) {
  const [carry, setCarry] = useState<Carry | null>(null);
  const moved = useRef(false);
  const begin = (id: string) => (event: PointerEvent<HTMLElement>) => {
    // Touch pans the grid instead; a long press offers "Keep in Dock".
    if (event.pointerType === "touch") return;
    moved.current = false;
    startPointerDrag(
      event,
      ({ dx, dy, clientX, clientY }) => {
        if (!moved.current && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
        moved.current = true;
        hoverDock({ x: clientX, y: clientY });
        setCarry({ id, x: clientX, y: clientY });
      },
      ({ clientX, clientY, cancelled }) => {
        setCarry(null);
        if (!moved.current) return;
        if (cancelled) hoverDock(null);
        else if (dropOnDock(id, clientX, clientY)) onDropped();
      },
    );
  };
  return { carry, begin, dragged: () => moved.current };
}
