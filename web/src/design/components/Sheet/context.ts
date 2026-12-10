import { createContext, useContext } from "react";

/** What a sheet shares with its pages and footers. */
export type SheetContextValue = {
  /** The footer bar that `SheetFooter` fills; `null` until it is mounted. */
  footer: HTMLElement | null;
  close: () => void;
};

export const SheetContext = createContext<SheetContextValue | null>(null);
/** Whether the page holding a footer is the one on screen. */
export const SheetPageContext = createContext(true);

export function useSheet(): SheetContextValue | null {
  return useContext(SheetContext);
}
