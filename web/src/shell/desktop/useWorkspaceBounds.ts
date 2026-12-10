import { type RefObject, useLayoutEffect, useState } from "react";
import type { Bounds } from "../wm/geometry";

/** Live size of the element windows live in; null before the first measure. */
export function useWorkspaceBounds(ref: RefObject<HTMLElement | null>): Bounds | null {
  const [bounds, setBounds] = useState<Bounds | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const observer = new ResizeObserver(() => setBounds({ width: el.clientWidth, height: el.clientHeight }));
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
  return bounds;
}
