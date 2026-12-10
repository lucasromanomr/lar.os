import { useCallback, useEffect, useRef, useState } from "react";

/** "leaving" lasts as long as the windows' way back, so they still animate home. */
export type MissionPhase = "off" | "on" | "leaving";

const LEAVE_MS = 420;

/**
 * State of Mission Control and its keys: Ctrl+↑ or F3 toggles it, Escape leaves it.
 * Ctrl+Alt+↑ is left alone, since that maximises the front window.
 * Entering makes the windows' contents inert, which drops their focus: leaving puts it back on
 * the element that had it, or on the window picked with `pick`.
 */
export function useMissionControl() {
  const [phase, setPhase] = useState<MissionPhase>("off");
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const returnFocus = useRef<Element | null>(null);

  const show = useCallback(() => {
    clearTimeout(timer.current);
    setPhase((current) => {
      if (current !== "on") returnFocus.current = document.activeElement;
      return "on";
    });
  }, []);
  const hide = useCallback(() => {
    setPhase((current) => (current === "on" ? "leaving" : current));
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setPhase("off"), LEAVE_MS);
  }, []);
  const active = phase === "on";
  const toggle = useCallback(() => (active ? hide() : show()), [active, hide, show]);
  /** Leaves and focuses `target` (the chosen window) instead of what had focus before. */
  const pick = useCallback(
    (target: HTMLElement | null) => {
      returnFocus.current = target;
      hide();
    },
    [hide],
  );

  // Runs once the tiles are gone and the windows' contents are no longer inert.
  useEffect(() => {
    if (active) return;
    const target = returnFocus.current;
    returnFocus.current = null;
    if (target instanceof HTMLElement && target.isConnected) target.focus();
  }, [active]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const combo = (event.ctrlKey && !event.altKey && event.key === "ArrowUp") || event.key === "F3";
      if (combo) {
        event.preventDefault();
        // A held key repeats: only the first press toggles.
        if (!event.repeat) toggle();
      } else if (active && event.key === "Escape") {
        event.preventDefault();
        hide();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, hide, toggle]);

  useEffect(() => () => clearTimeout(timer.current), []);

  return { phase, active, show, hide, toggle, pick };
}
