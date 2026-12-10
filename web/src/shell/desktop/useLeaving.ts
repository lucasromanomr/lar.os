import { useCallback, useEffect, useRef, useState } from "react";

export type Leaving = "close" | "minimize";

/** Longest closing animation plus margin: the change happens then even if no end event came. */
const FALLBACK_MS = 600;

/**
 * Windows playing their closing or minimizing animation. The real change (`apply`) waits for
 * the window to report the animation's end (`settle`), or for a short timer when nothing
 * animates (hidden tab, animations off in an odd browser).
 */
export function useLeaving(apply: (id: string, kind: Leaving) => void) {
  // The ref answers synchronously (no double close); the state re-renders the windows.
  const pending = useRef(new Map<string, Leaving>());
  const [leaving, setLeaving] = useState<ReadonlyMap<string, Leaving>>(new Map());
  const applyRef = useRef(apply);
  useEffect(() => {
    applyRef.current = apply;
  }, [apply]);

  const settle = useCallback((id: string) => {
    const kind = pending.current.get(id);
    if (!kind) return;
    pending.current.delete(id);
    setLeaving(new Map(pending.current));
    applyRef.current(id, kind);
  }, []);

  const start = useCallback(
    (id: string, kind: Leaving) => {
      if (pending.current.has(id)) return;
      pending.current.set(id, kind);
      setLeaving(new Map(pending.current));
      setTimeout(() => settle(id), FALLBACK_MS);
    },
    [settle],
  );

  return { leaving, start, settle };
}
