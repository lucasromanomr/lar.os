import { useEffect, useState } from "react";
import type { LogFeed, ViewLine } from "./logFeed";

const TAIL = 200;
const KEEP = 2000;

/** Retains a bounded buffer and numbers rows across the buffer's scrolling cutoff. */
export function useLogFeed(feed: LogFeed) {
  const [buffer, setBuffer] = useState<{ lines: ViewLine[]; base: number }>({ lines: [], base: 0 });
  const [paused, setPaused] = useState(false);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (paused) return undefined;
    let open = true;
    const fail = () => { if (open) setFailed(true); };
    if (feed.follow) {
      const close = feed.follow(TAIL, (line) => {
        if (!open) return;
        setBuffer((old) => {
          const drop = Math.max(0, old.lines.length - KEEP + 1);
          return { lines: [...old.lines.slice(drop), line], base: old.base + drop };
        });
      }, fail);
      return () => { open = false; close(); };
    }
    void feed.load(TAIL).then((lines) => {
      if (open) setBuffer((old) => ({ lines, base: old.base + old.lines.length }));
    }, fail);
    return () => { open = false; };
  }, [feed, paused]);

  const toggle = () => {
    if (paused) {
      setBuffer((old) => ({ lines: [], base: old.base + old.lines.length }));
      setFailed(false);
    }
    setPaused(!paused);
  };

  return { ...buffer, failed, paused, toggle };
}
