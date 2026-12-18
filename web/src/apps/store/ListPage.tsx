import type { AppDto } from "@/api/apps";
import type { AppUpdateDto } from "@/api/appJobs";
import { AppListPage } from "./AppListPage";
import type { ListOptions } from "./filters";
import type { StoreView } from "./view";

type Props = {
  view: Exclude<StoreView, { kind: "discover" | "sources" | "directory" | "saved" }>;
  options: ListOptions;
  onOptions: (options: ListOptions) => void;
  installed: ReadonlyMap<string, AppDto>;
  updates: ReadonlyMap<string, AppUpdateDto>;
  onOpenApp: (id: string) => void;
  onManageSources?: () => void;
};

/** Picks what a list view asks the server for and which store ids it keeps. */
export function ListPage({ view, installed, updates, ...rest }: Props) {
  switch (view.kind) {
    case "category":
      return <AppListPage query={{ category: view.name }} {...rest} />;
    case "search":
      return <AppListPage query={{ q: view.text }} {...rest} />;
    case "installed":
      return <AppListPage query={{}} only={new Set(installed.keys())} emptyKey="apps.store.noneInstalled" {...rest} />;
    case "updates":
      return <AppListPage query={{}} only={new Set(updates.keys())} emptyKey="apps.store.upToDate" {...rest} />;
    case "all":
      return <AppListPage query={{}} {...rest} />;
  }
}
