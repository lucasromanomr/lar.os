import type { MouseEvent } from "react";
import { useCallback, useMemo, useState } from "react";
import type { Reveal } from "./useReveal";

type State = { key: string; paths: ReadonlySet<string>; selecting: boolean };

/**
 * Selected item paths. Plain click picks one; Cmd/Ctrl + click adds or removes.
 * A new `reveal` (an item found by the global search) replaces the selection with that item.
 */
export function useSelection(resetKey: string, reveal?: Reveal) {
  const [state, setState] = useState<State>(() => ({
    key: resetKey,
    selecting: false,
    paths: new Set(reveal ? [reveal.path] : []),
  }));
  const [seen, setSeen] = useState(reveal?.seq ?? 0);
  if (state.key !== resetKey || (reveal && reveal.seq !== seen)) {
    // Adjusting state during render: React re-renders before showing the old selection.
    setSeen(reveal?.seq ?? 0);
    setState({ key: resetKey, paths: new Set(reveal ? [reveal.path] : []), selecting: false });
  }
  // A new folder starts with nothing selected.
  const { paths, selecting } = state;

  const set = useCallback((next: ReadonlySet<string>) => setState({ key: resetKey, paths: next, selecting }), [resetKey, selecting]);

  const click = useCallback(
    (path: string, event?: Pick<MouseEvent, "metaKey" | "ctrlKey">) => {
      if (!selecting && !(event?.metaKey || event?.ctrlKey)) return set(new Set([path]));
      const next = new Set(paths);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      set(next);
    },
    [paths, set, selecting],
  );

  /** Right-click on an item outside the selection selects only it, like Finder. */
  const ensure = useCallback((path: string) => !paths.has(path) && set(new Set([path])), [paths, set]);
  const clear = useCallback(() => set(new Set()), [set]);

  const begin = useCallback(() => setState((prev) => ({ ...prev, selecting: true })), []);
  const done = useCallback(() => setState({ key: resetKey, paths: new Set(), selecting: false }), [resetKey]);
  return useMemo(() => ({ paths, click, ensure, clear, selecting, begin, done }), [paths, click, ensure, clear, selecting, begin, done]);
}

export type Selection = ReturnType<typeof useSelection>;
