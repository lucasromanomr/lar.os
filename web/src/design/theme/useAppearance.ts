import { useSyncExternalStore } from "react";
import { type Appearance, getAppearance, setAppearance, subscribeAppearance } from "./appearance";

/** Current appearance plus a setter; re-renders when any part of the app changes it. */
export function useAppearance(): [Appearance, (change: Partial<Appearance>) => void] {
  const value = useSyncExternalStore(subscribeAppearance, getAppearance, getAppearance);
  return [value, setAppearance];
}
