import { type RefObject, useLayoutEffect, useState } from "react";
import { keyboardResized } from "@/lib/keyboardViewport";
import type { Bounds } from "../wm/geometry";

/** Live size of the element windows live in; null before the first measure. */
export function useWorkspaceBounds(ref: RefObject<HTMLElement | null>): Bounds | null {
  const [bounds, setBounds] = useState<Bounds | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const observer = new ResizeObserver(() => {
      const width = el.clientWidth;
      const height = el.clientHeight;
      // A resize can reach this observer one frame before the fixed desktop
      // recovers its height. Clamping a floating window to it is irreversible.
      const typing = keyboardResized();
      setBounds((previous) => {
        if (previous?.width === width && (previous.height === height || (typing && height < previous.height))) {
          return previous;
        }
        return { width, height };
      });
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
  return bounds;
}
