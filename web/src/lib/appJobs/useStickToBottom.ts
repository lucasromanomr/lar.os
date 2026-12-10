import { useCallback, useEffect, useRef, useState } from "react";

/** How close to the end, in pixels, still counts as "at the bottom". */
const SLACK = 24;

/** Whether a scroll box shows its last pixels. */
export function isAtBottom(box: { scrollTop: number; scrollHeight: number; clientHeight: number }): boolean {
  return box.scrollHeight - box.scrollTop - box.clientHeight <= SLACK;
}

/**
 * Keeps a log box (put `ref` on it) scrolled to its newest line as it renders new lines, until
 * the person scrolls up; scrolling back down (or `jump`) follows again. `following` says which,
 * for a "latest" button.
 */
export function useStickToBottom<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [following, setFollowing] = useState(true);
  const follow = useRef(true);

  const onScroll = useCallback(() => {
    const el = ref.current;
    if (!el) return;
    const bottom = isAtBottom(el);
    if (bottom !== follow.current) {
      follow.current = bottom;
      setFollowing(bottom);
    }
  }, []);

  const jump = useCallback(() => {
    follow.current = true;
    setFollowing(true);
    ref.current?.scrollTo({ top: ref.current.scrollHeight });
  }, []);

  // After every render: new lines may have arrived.
  useEffect(() => {
    if (follow.current) ref.current?.scrollTo({ top: ref.current.scrollHeight });
  });

  return { ref, following, onScroll, jump };
}
