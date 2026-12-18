import { useCallback, useEffect, useRef, useState } from "react";

export type Leaving = "close" | "minimize";

/** Longest closing animation plus margin: the change happens then even if no end event came. */
const FALLBACK_MS = 600;

/**
 * Windows playing their closing or minimizing animation. The real change waits for the
 * animation's end or a short timer. Reopening a window cancels both.
 */
export function useLeaving(apply: (id: string, kind: Leaving) => void) {
  const timers = useRef(new Map<string, { kind: Leaving; timer: ReturnType<typeof setTimeout> }>());
  const [leaving, setLeaving] = useState<ReadonlyMap<string, Leaving>>(new Map());
  const applyRef = useRef(apply);
  useEffect(() => {
    applyRef.current = apply;
  }, [apply]);
  useEffect(() => {
    const active = timers.current;
    return () => {
      active.forEach(({ timer }) => clearTimeout(timer));
      active.clear();
    };
  }, []);

  const cancel = useCallback((id: string) => {
    const pending = timers.current.get(id);
    if (!pending) return;
    clearTimeout(pending.timer);
    timers.current.delete(id);
    setLeaving((current) => {
      const next = new Map(current);
      next.delete(id);
      return next;
    });
    return pending.kind;
  }, []);

  const settle = useCallback((id: string) => {
    const kind = cancel(id);
    if (kind) applyRef.current(id, kind);
  }, [cancel]);

  const start = useCallback(
    (id: string, kind: Leaving) => {
      if (timers.current.has(id)) return;
      timers.current.set(id, { kind, timer: setTimeout(() => settle(id), FALLBACK_MS) });
      setLeaving((current) => new Map(current).set(id, kind));
    },
    [settle],
  );

  return { leaving, start, cancel, settle };
}
