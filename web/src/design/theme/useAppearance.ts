import { useSyncExternalStore } from "react";
import { type Appearance, chooseAppearance, getAppearance, subscribeAppearance } from "./appearance";

/**
 * Current appearance plus a setter for the user's choices (see `setAppearanceChooser`); re-renders
 * when any part of the app changes it.
 */
export function useAppearance(): [Appearance, (change: Partial<Appearance>) => void] {
  const value = useSyncExternalStore(subscribeAppearance, getAppearance, getAppearance);
  return [value, chooseAppearance];
}
