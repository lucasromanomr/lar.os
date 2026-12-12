import { useEffect, useState } from "react";
import { useMediaQuery } from "@/design";
import { isTyping, keyboardResized } from "@/lib/keyboardViewport";
import { DESKTOP_QUERY } from "./desktopQuery";

/** Longer than a virtual keyboard takes to close on iOS and Android. */
const KEYBOARD_MS = 600;

// Keep the same windows mounted when a browser resizes the layout for a keyboard.
function keepShell(): boolean {
  return isTyping() || keyboardResized();
}

export function useDesktopShell(): boolean {
  const matches = useMediaQuery(DESKTOP_QUERY);
  const [shown, setShown] = useState(matches);
  // Adjusting state during render: follow the query at once unless a field has focus.
  if (matches !== shown && !keepShell()) setShown(matches);
  useEffect(() => {
    if (matches === shown) return;
    // focusout fires before focus lands elsewhere, and the keyboard takes a moment to slide
    // away: look again once both are done.
    let timer: ReturnType<typeof setTimeout> | undefined;
    const settle = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (!keepShell()) setShown(window.matchMedia(DESKTOP_QUERY).matches);
      }, KEYBOARD_MS);
    };
    document.addEventListener("focusout", settle);
    window.addEventListener("resize", settle);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("focusout", settle);
      window.removeEventListener("resize", settle);
    };
  }, [matches, shown]);
  return shown;
}
