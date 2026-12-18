import { useCallback, useMemo, useState } from "react";
import { useFilesPrefs } from "./useFilesPrefs";
import { back, current, forward, startHistory, visit, withoutRecents, type Location } from "../lib/history";

/** Current location plus back/forward over the visit history. */
export function useHistoryNav() {
  const { showRecents } = useFilesPrefs();
  const [stored, setHistory] = useState(startHistory);
  const history = showRecents ? stored : withoutRecents(stored);
  // Prune before rendering so neither the old list nor a back/forward target can leak through.
  if (history !== stored) setHistory(history);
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
