import { useCallback, useEffect, useRef, useState } from "react";
import { useMediaQuery } from "@/design";
import { useFullscreenMaximize } from "../../common/fullscreenMaximize";
import type { Win } from "../../wm/windows";

/**
 * Full screen when maximized (Settings > Appearance, touch devices only): while the front
 * window is maximized it covers the whole screen and the Dock and clock step aside. A grabber
 * at the bottom brings the Dock back (`showDock`) to switch apps: the app picked from it opens
 * full screen too, like switching apps on iPadOS. Touching the window (`hideDock`) puts the
 * Dock away; restoring or minimizing the window goes back to the desktop.
 */
export function useImmersive(top: Win | undefined, missionActive: boolean, maximize: (id: string) => void) {
  const [enabled] = useFullscreenMaximize();
  const touch = useMediaQuery("(any-pointer: coarse)");
  const on = enabled && touch;
  const active = on && !missionActive && top !== undefined && !top.minimized && top.zone === "maximize";
  const [dockShown, setDockShown] = useState(false);
  // Set while the Dock is out to switch apps: the next front window is maximized.
  const switching = useRef(false);
  // Leaving full screen forgets the revealed Dock, so the next time starts clean.
  if (!active && dockShown) setDockShown(false);
  const showDock = useCallback(() => {
    switching.current = true;
    setDockShown(true);
  }, []);
  const hideDock = useCallback(() => {
    switching.current = false;
    setDockShown(false);
  }, []);
  /** Puts the Dock away for an app being opened, which then fills the screen too. */
  const closeDock = useCallback(() => setDockShown(false), []);
  const topId = top?.id;
  const topFloats = top !== undefined && !top.minimized && top.zone !== "maximize";
  useEffect(() => {
    if (!switching.current || !topId || !topFloats || !on) return;
    switching.current = false;
    maximize(topId);
  }, [topId, topFloats, on, maximize]);
  return { active, dockShown, showDock, hideDock, closeDock };
}
