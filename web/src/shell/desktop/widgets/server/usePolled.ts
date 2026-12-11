// Asks the server again every few seconds while a widget is on screen, keeping the last
// answers for small charts. Skips rounds while the page is hidden.
import { useEffect, useRef, useState } from "react";

type State<T> = { key: string; samples: T[]; failed: boolean };

/** Last answers of `load` (oldest first, at most `keep`), refreshed every `everyMs`; they start over when `key` changes. */
export function usePolled<T>(key: string, load: () => Promise<T>, everyMs: number, keep = 1): { data: T | undefined; samples: readonly T[]; failed: boolean } {
  const [state, setState] = useState<State<T>>({ key, samples: [], failed: false });
  const loader = useRef(load);
  useEffect(() => {
    loader.current = load;
  });
  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const next = () => {
      if (live) timer = setTimeout(tick, everyMs);
    };
    const keepAnswer = (data: T) =>
      setState((old) => {
        const samples = old.key === key ? old.samples : [];
        return { key, samples: [...samples.slice(Math.max(0, samples.length - keep + 1)), data], failed: false };
      });
    const tick = () => {
      if (globalThis.document?.visibilityState === "hidden") return next();
      loader.current().then(
        (data) => live && keepAnswer(data),
        () => live && setState((old) => ({ key, samples: old.key === key ? old.samples : [], failed: true })),
      ).finally(next);
    };
    tick();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [key, everyMs, keep]);
  const samples = state.key === key ? state.samples : [];
  return { data: samples.at(-1), samples, failed: state.key === key && state.failed };
}
