import { useSyncExternalStore } from "react";
import { snapshot, subscribe, type AppEventsState } from "./appEvents";

/** Live app jobs and an `appsVersion` counter; reload installed apps when it changes. */
export function useAppEvents(): AppEventsState {
  return useSyncExternalStore(subscribe, snapshot);
}

/** Subscribe just to this app, so a transfer does not redraw the entire catalog. */
export function useAppJob(appId: string) {
  return useSyncExternalStore(subscribe, () => snapshot().jobs.get(appId));
}
