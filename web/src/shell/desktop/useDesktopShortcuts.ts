import { useEffect } from "react";
import { zoneForArrow } from "../wm/snap";
import type { WindowManager } from "./useWindowManager";

const ARROWS = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" } as const;

/**
 * Keyboard control of the front window: Ctrl+Option/Alt+arrows snap it (halves, quarters,
 * maximize; down from a full or quarter zone restores), Ctrl+Option+W closes it.
 */
export function useDesktopShortcuts(wm: WindowManager) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const top = wm.top;
      if (!top || !event.ctrlKey || !event.altKey) return;
      if (event.code === "KeyW") {
        event.preventDefault();
        wm.close(top.id);
        return;
      }
      const arrow = ARROWS[event.key as keyof typeof ARROWS];
      if (!arrow) return;
      event.preventDefault();
      const zone = zoneForArrow(top.zone, arrow);
      if (zone) wm.snap(top.id, zone);
      else wm.unsnap(top.id);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [wm]);
}
