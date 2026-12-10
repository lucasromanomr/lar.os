import { useCallback, useEffect, useRef, useState } from "react";

export type Async<T> = { data: T | undefined; failed: boolean; loading: boolean; reload: () => void };

type Answer<T> = { key: string; round: number; data?: T; failed: boolean };

/**
 * Runs `load` when `key` changes (or `reload` is called) and keeps the latest answer. Answers
 * for an older key are dropped, so fast typing never shows stale results; a failed reload
 * keeps the data it already had.
 */
export function useAsync<T>(key: string, load: () => Promise<T>): Async<T> {
  const [answer, setAnswer] = useState<Answer<T>>({ key: "", round: -1, failed: false });
  const [round, setRound] = useState(0);
  const reload = useCallback(() => setRound((r) => r + 1), []);
  // The latest `load` without re-running the effect for every new closure.
  const loader = useRef(load);
  useEffect(() => {
    loader.current = load;
  });

  useEffect(() => {
    let live = true;
    loader.current().then(
      (data) => live && setAnswer({ key, round, data, failed: false }),
      () => live && setAnswer((old) => ({ key, round, data: old.key === key ? old.data : undefined, failed: true })),
    );
    return () => {
      live = false;
    };
  }, [key, round]);

  const current = answer.key === key;
  return { data: current ? answer.data : undefined, failed: current && answer.failed, loading: !current || answer.round !== round, reload };
}
