// Pure rules behind the Store's own lists: Installed and Updates, and the listing options.
import type { AppDto, StoreAppSummaryDto, StoreQuery } from "@/api/apps";
import type { AppUpdateDto } from "@/api/appJobs";

/** How a list is ordered: by name, or most recently changed in the catalog first. */
export type StoreSort = "name" | "updated";

/** Which stores' apps a list keeps: every store, the built-in one, or only stores the user added. */
export type StoreOrigin = "all" | "official" | "thirdParty";

/**
 * Options the user picks above a list; kept while moving between lists. `source` is a source id,
 * empty for all; `noSystemAccess` leaves out apps that ask for system access; `hideInstalled`
 * leaves out apps already on the server.
 */
export type ListOptions = {
  sort: StoreSort;
  allArchitectures: boolean;
  source: string;
  origin: StoreOrigin;
  noSystemAccess: boolean;
  hideInstalled: boolean;
};

export const DEFAULT_OPTIONS: ListOptions = { sort: "name", allArchitectures: false, source: "", origin: "all", noSystemAccess: false, hideInstalled: false };

/** How many of the options in the Filters menu are on (the badge on its button). */
export function activeFilterCount(options: ListOptions): number {
  return [options.origin !== "all", options.noSystemAccess, options.hideInstalled].filter(Boolean).length;
}

/**
 * What the server filters: sort, processors, one store (a picked store wins over "official") and
 * apps without system access. `builtinId` is the built-in store's id.
 */
export function serverQuery(options: ListOptions, builtinId: string | undefined, everyArch: boolean): StoreQuery {
  const source = options.source || (options.origin === "official" ? builtinId : undefined);
  return {
    ...(options.allArchitectures || everyArch ? { arch: "all" } : {}),
    ...(options.sort === "updated" ? { sort: "updated" } : {}),
    ...(source ? { source } : {}),
    ...(options.noSystemAccess ? { access: "none" } : {}),
  };
}

/**
 * What the screen filters from the server's answer: stores the user added (all but the built-in
 * one) and, unless `keepInstalled`, apps already installed.
 */
export function keepListed(
  apps: readonly StoreAppSummaryDto[],
  options: ListOptions,
  builtinId: string | undefined,
  installed: ReadonlySet<string>,
): StoreAppSummaryDto[] {
  return apps.filter(
    (a) => (options.origin !== "thirdParty" || a.storeId !== builtinId) && !(options.hideInstalled && installed.has(a.id)),
  );
}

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
