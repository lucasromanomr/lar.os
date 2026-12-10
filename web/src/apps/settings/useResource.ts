import { type Dispatch, type SetStateAction, useCallback, useEffect, useRef, useState } from "react";

/** One server resource on a page: its data, whether the last load failed, and setters. */
export type Resource<T> = {
  data: T | null;
  failed: boolean;
  /** Loads again; resolves once the answer is in. */
  reload: () => Promise<void>;
  /**
   * Replaces the data with what a change call answered, without another request. Reads already on
   * their way are dropped, since the change is newer; an update of data not loaded yet reads again.
   */
  set: Dispatch<SetStateAction<T | null>>;
};

/**
 * Loads `load` on mount, again whenever `load` changes (memoize it with useCallback), and every
 * `refreshMs` when given. An answer that arrives after a newer request started is dropped, so a
 * slow old response never overwrites a newer one.
 */
export function useResource<T>(load: () => Promise<T>, refreshMs?: number): Resource<T> {
  const [data, setData] = useState<T | null>(null);
  const [failed, setFailed] = useState(false);
  const ticket = useRef(0);
  const loaded = useRef(false);

  const fetchInto = useCallback(() => {
    const mine = ++ticket.current;
    return load().then(
      (value) => {
        if (mine !== ticket.current) return;
        loaded.current = true;
        setData(value);
        setFailed(false);
      },
      () => {
        if (mine === ticket.current) setFailed(true);
      },
    );
  }, [load]);

  useEffect(() => {
    void fetchInto();
    const timer = refreshMs ? setInterval(fetchInto, refreshMs) : undefined;
    return () => {
      ticket.current += 1; // drop answers that arrive after unmount
      clearInterval(timer);
    };
  }, [fetchInto, refreshMs]);

  const set = useCallback<Dispatch<SetStateAction<T | null>>>((next) => {
    ticket.current += 1;
    setData(next);
    // An updater of data that never loaded has nothing to apply to: fetch the whole snapshot.
    if (typeof next === "function") {
      if (!loaded.current) void fetchInto();
    } else if (next !== null) {
      loaded.current = true;
    }
  }, [fetchInto]);

  return { data, failed, reload: fetchInto, set };
}
