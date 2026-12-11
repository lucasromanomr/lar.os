import { createContext, useContext } from "react";
import type { AppDto } from "@/api/apps";
import type { AppUpdateDto } from "@/api/appJobs";

/** Installed apps keyed by store id, loaded once by the Store window. */
export const InstalledContext = createContext<ReadonlyMap<string, AppDto>>(new Map());

/** Updates waiting for installed apps, keyed by store id (see `updatesByStoreId`). */
export const UpdatesContext = createContext<ReadonlyMap<string, AppUpdateDto>>(new Map());

export function useInstalled(storeId: string): AppDto | undefined {
  return useContext(InstalledContext).get(storeId);
}

export function useUpdate(storeId: string): AppUpdateDto | undefined {
  return useContext(UpdatesContext).get(storeId);
}
