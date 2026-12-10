import { useSyncExternalStore } from "react";
import { snapshot, subscribe, type AppEventsState } from "./appEvents";

/** Live app jobs and an `appsVersion` counter; reload installed apps when it changes. */
export function useAppEvents(): AppEventsState {
  return useSyncExternalStore(subscribe, snapshot);
}
