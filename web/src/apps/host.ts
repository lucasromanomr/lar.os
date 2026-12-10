import { createContext, useContext } from "react";

/** How the app is being shown: a desktop window or a full-screen page on iPhone/iPad. */
export type AppHost = {
  layout: "window" | "screen";
  /** Closes the window or goes back to the home screen. */
  close: () => void;
};

export const AppHostContext = createContext<AppHost>({ layout: "window", close: () => {} });

/** Lets an app adapt to where it runs (e.g. a back button only on full screen). */
export function useAppHost(): AppHost {
  return useContext(AppHostContext);
}
