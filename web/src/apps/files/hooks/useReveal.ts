// An item the global search found: Files opens its folder with the item selected and in view.
import { useEffect, useRef, useState } from "react";
import { filesRequests } from "../openFilesAt";

/** One request to show `path` inside folder `dir`; `seq` tells repeated requests apart. */
export type Reveal = { dir: string; path: string; seq: number };

/** The item at `path` on screen (items carry `data-path`); compared as text, so any name works. */
export function findItem(path: string): Element | undefined {
  return [...document.querySelectorAll("[data-path]")].find((e) => e.getAttribute("data-path") === path);
}

/**
 * Scrolls the revealed item into view once it is on screen. `ready` turns true when the
 * folder's items have rendered; each request scrolls once, so later reloads leave the view alone.
 */
export function useRevealScroll(reveal: Reveal | undefined, ready: boolean): void {
  const done = useRef(0);
  useEffect(() => {
    if (!reveal || !ready || done.current === reveal.seq) return;
    const item = findItem(reveal.path);
    if (!item) return;
    done.current = reveal.seq;
    item.scrollIntoView({ block: "nearest" });
  }, [reveal, ready]);
}

/**
 * Takes the places asked for from outside Files: calls `go` with the folder and returns the item
 * to reveal in it, if the request named one.
 */
export function useFilesRequests(go: (dir: string) => void): Reveal | undefined {
  const [reveal, setReveal] = useState<Reveal | undefined>(undefined);
  filesRequests.useRequests(({ dir, select }) => {
    go(dir);
    setReveal((last) => (select === undefined ? undefined : { dir, path: select, seq: (last?.seq ?? 0) + 1 }));
  });
  return reveal;
}
