// A place in the window's title bar where an app's layout can put a control (the sidebar
// toggle), so it sits in the same spot in every window. The shell provides the element; where
// there is no title bar (full-screen apps on iPhone and iPad) it is null.
import { createContext, useContext } from "react";

/** The title bar element controls are portalled into, or null where the app has no title bar. */
export const TitleSlotContext = createContext<HTMLElement | null>(null);

/** The window's title-bar slot, or null outside a window. */
export function useTitleSlot(): HTMLElement | null {
  return useContext(TitleSlotContext);
}
