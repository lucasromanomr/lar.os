import { useEffect, useState } from "react";
import { useMediaQuery } from "@/design";
import { DESKTOP_QUERY } from "./desktopQuery";

/** Whether a text field (or other editable element) has focus, so a virtual keyboard may be up. */
export function isTyping(element: Element | null = document.activeElement): boolean {
  if (!(element instanceof HTMLElement)) return false;
  if (element.isContentEditable || element instanceof HTMLTextAreaElement || element instanceof HTMLSelectElement) return true;
  return element instanceof HTMLInputElement && !NON_TEXT_INPUTS.has(element.type);
}

/** Longer than a virtual keyboard takes to close on iOS and Android. */
const KEYBOARD_MS = 600;

const NON_TEXT_INPUTS = new Set(["button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit"]);

/**
 * DESKTOP_QUERY, but steady while the user types. On Android the page is laid out above the
 * virtual keyboard (`interactive-widget=resizes-content`), so on an opened foldable or a tablet
 * in landscape the keyboard alone pushes the short side under the threshold; switching shells
 * then would unmount the desktop, and with it the very launcher or window being typed into.
 * The choice catches up as soon as no text field has focus.
 */
export function useDesktopShell(): boolean {
  const matches = useMediaQuery(DESKTOP_QUERY);
  const [shown, setShown] = useState(matches);
  // Adjusting state during render: follow the query at once unless a field has focus.
  if (matches !== shown && !isTyping()) setShown(matches);
  useEffect(() => {
    if (matches === shown) return;
    // focusout fires before focus lands elsewhere, and the keyboard takes a moment to slide
    // away: look again once both are done.
    let timer: ReturnType<typeof setTimeout> | undefined;
    const settle = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (!isTyping()) setShown(window.matchMedia(DESKTOP_QUERY).matches);
      }, KEYBOARD_MS);
    };
    document.addEventListener("focusout", settle);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("focusout", settle);
    };
  }, [matches, shown]);
  return shown;
}
