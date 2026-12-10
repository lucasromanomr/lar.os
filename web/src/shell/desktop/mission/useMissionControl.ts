import { useCallback, useEffect, useRef, useState } from "react";

/** "leaving" lasts as long as the windows' way back, so they still animate home. */
export type MissionPhase = "off" | "on" | "leaving";

const LEAVE_MS = 420;

/**
 * State of Mission Control and its keys: Ctrl+↑ or F3 toggles it, Escape leaves it.
 * Ctrl+Alt+↑ is left alone, since that maximises the front window.
 */
export function useMissionControl() {
  const [phase, setPhase] = useState<MissionPhase>("off");
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const show = useCallback(() => {
    clearTimeout(timer.current);
    setPhase("on");
  }, []);
  const hide = useCallback(() => {
    setPhase((current) => (current === "on" ? "leaving" : current));
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setPhase("off"), LEAVE_MS);
  }, []);
  const active = phase === "on";
  const toggle = useCallback(() => (active ? hide() : show()), [active, hide, show]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const combo = (event.ctrlKey && !event.altKey && event.key === "ArrowUp") || event.key === "F3";
      if (combo) {
        event.preventDefault();
        toggle();
      } else if (active && event.key === "Escape") {
        event.preventDefault();
        hide();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, hide, toggle]);

  useEffect(() => () => clearTimeout(timer.current), []);

  return { phase, active, show, hide, toggle };
}
