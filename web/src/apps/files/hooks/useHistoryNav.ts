import { useCallback, useMemo, useState } from "react";
import { back, current, forward, startHistory, visit, type Location } from "../lib/history";

/** Current location plus back/forward over the visit history. */
export function useHistoryNav() {
  const [history, setHistory] = useState(startHistory);
  const go = useCallback((to: Location) => setHistory((h) => visit(h, to)), []);
  const goBack = useCallback(() => setHistory(back), []);
  const goForward = useCallback(() => setHistory(forward), []);
  return useMemo(
    () => ({
      location: current(history),
      canBack: history.index > 0,
      canForward: history.index < history.stack.length - 1,
      go,
      goBack,
      goForward,
    }),
    [history, go, goBack, goForward],
  );
}

export type HistoryNav = ReturnType<typeof useHistoryNav>;
