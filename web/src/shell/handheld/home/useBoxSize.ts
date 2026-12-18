import { type RefObject, useLayoutEffect, useState } from "react";

/** Measures the page rail's height and the home screen's usable width, inside its safe-area padding. */
export function useBoxSize(ref: RefObject<HTMLElement | null>): { width: number; height: number } {
  const [size, setSize] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const el = ref.current;
    const home = el?.parentElement;
    if (!el || !home) return;
    const read = () => {
      const { paddingLeft, paddingRight } = getComputedStyle(home);
      const width = home.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight);
      const height = el.clientHeight;
      setSize((old) => old.width === width && old.height === height ? old : { width, height });
    };
    read();
    const observer = new ResizeObserver(read);
    observer.observe(el);
    observer.observe(home);
    return () => observer.disconnect();
  }, [ref]);
  return size;
}
