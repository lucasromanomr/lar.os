import { createContext, useContext } from "react";
import type { AppDto } from "@/api/apps";

/** Installed apps keyed by store id, loaded once by the Store window. */
export const InstalledContext = createContext<ReadonlyMap<string, AppDto>>(new Map());

export function useInstalled(storeId: string): AppDto | undefined {
  return useContext(InstalledContext).get(storeId);
}
