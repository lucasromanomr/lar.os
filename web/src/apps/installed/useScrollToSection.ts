import { type RefObject, useEffect } from "react";
import type { AppSettingsTarget } from "./openAppSettings";

/** Frames to wait for a section that is still loading (about two seconds). */
const MAX_FRAMES = 120;

/** Scrolls the `[data-section]` element `target` names into view inside `root`, once it appears. */
export function useScrollToSection(root: RefObject<HTMLElement | null>, target: AppSettingsTarget | undefined): void {
  useEffect(() => {
    const section = target?.section;
    if (!section) return;
    let frame = 0;
    let handle = 0;
    const tryScroll = () => {
      const element = root.current?.querySelector(`[data-section="${section}"]`);
      if (element) element.scrollIntoView?.({ block: "start", behavior: "smooth" });
      else if (frame++ < MAX_FRAMES) handle = requestAnimationFrame(tryScroll);
    };
    tryScroll();
    return () => cancelAnimationFrame(handle);
  }, [root, target]);
}
