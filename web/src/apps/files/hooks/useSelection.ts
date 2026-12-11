import type { MouseEvent } from "react";
import { useCallback, useMemo, useState } from "react";
import type { Reveal } from "./useReveal";

const NONE: ReadonlySet<string> = new Set();

/**
 * Selected item paths. Plain click picks one; Cmd/Ctrl + click adds or removes.
 * A new `reveal` (an item found by the global search) replaces the selection with that item.
 */
export function useSelection(resetKey: string, reveal?: Reveal) {
  const [state, setState] = useState<{ key: string; paths: ReadonlySet<string> }>(() => ({
    key: resetKey,
    paths: new Set(reveal ? [reveal.path] : []),
  }));
  const [seen, setSeen] = useState(reveal?.seq ?? 0);
  if (reveal && reveal.seq !== seen) {
    // Adjusting state during render: React re-renders before showing the old selection.
    setSeen(reveal.seq);
    setState({ key: resetKey, paths: new Set([reveal.path]) });
  }
  // A new folder starts with nothing selected.
  const paths = state.key === resetKey ? state.paths : NONE;

  const set = useCallback((next: ReadonlySet<string>) => setState({ key: resetKey, paths: next }), [resetKey]);

  const click = useCallback(
    (path: string, event?: Pick<MouseEvent, "metaKey" | "ctrlKey">) => {
      if (!(event?.metaKey || event?.ctrlKey)) return set(new Set([path]));
      const next = new Set(paths);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      set(next);
    },
    [paths, set],
  );

  /** Right-click on an item outside the selection selects only it, like Finder. */
  const ensure = useCallback((path: string) => !paths.has(path) && set(new Set([path])), [paths, set]);
  const clear = useCallback(() => set(new Set()), [set]);

  return useMemo(() => ({ paths, click, ensure, clear }), [paths, click, ensure, clear]);
}

export type Selection = ReturnType<typeof useSelection>;
