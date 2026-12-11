// Pure rules behind the Store's own lists: Installed and Updates, and the listing options.
import type { AppDto } from "@/api/apps";
import type { AppUpdateDto } from "@/api/appJobs";

/** How a list is ordered: by name, or most recently changed in the catalog first. */
export type StoreSort = "name" | "updated";

/** Options the user picks above a list; kept while moving between lists. `source` is a source id, empty for all. */
export type ListOptions = { sort: StoreSort; allArchitectures: boolean; source: string };

export const DEFAULT_OPTIONS: ListOptions = { sort: "name", allArchitectures: false, source: "" };

/**
 * Updates waiting for installed apps, by the store id the app came from (its own id for apps
 * installed another way), so a store tile can offer the update.
 */
export function updatesByStoreId(apps: readonly AppDto[], updates: readonly AppUpdateDto[]): Map<string, AppUpdateDto> {
  const map = new Map<string, AppUpdateDto>();
  for (const update of updates) {
    const app = apps.find((a) => a.id === update.appId);
    if (!app) continue;
    map.set(app.source.kind === "store" ? app.source.storeId : app.id, update);
  }
  return map;
}

/** How many installed apps came from the store (what the Installed list shows). */
export function storeInstalledCount(apps: readonly AppDto[]): number {
  return apps.filter((a) => a.source.kind === "store").length;
}
