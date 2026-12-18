import { lazy, Suspense } from "react";
import { CircleAlert } from "@/design/icons";
import type { AppDto, StoreHomeDto, StoreSourceDto } from "@/api/apps";
import type { AppUpdateDto } from "@/api/appJobs";
import { Button, EmptyState, LoadingView } from "@/design";
import { t } from "@/i18n";
import type { Async } from "@/lib/useAsync";
import { AppDetail } from "./AppDetail";
import { DiscoverPage } from "./DiscoverPage";
import type { ListOptions } from "./filters";
import { ListPage } from "./ListPage";
import { SavedPage } from "./SavedPage";
import { Skeleton } from "./Skeleton";
import { SourcesPage } from "./sources/SourcesPage";
import type { StoreView } from "./view";

const AppDirectory = lazy(() => import("./AppDirectory").then((module) => ({ default: module.AppDirectory })));

type Props = {
  view: StoreView;
  /** An app's page, on top of the view. */
  detail: string | null;
  home: Async<StoreHomeDto>;
  sources: StoreSourceDto[] | undefined;
  counts: { installed: number; updates: number };
  options: ListOptions;
  onOptions: (options: ListOptions) => void;
  installed: ReadonlyMap<string, AppDto>;
  updates: ReadonlyMap<string, AppUpdateDto>;
  /** Discover lists the categories itself when the sidebar is hidden. */
  showCategories: boolean;
  onOpenApp: (id: string) => void;
  onNavigate: (view: StoreView) => void;
  /** A source was added, turned on or off, or removed: the catalog changed. */
  onSourcesChanged: () => void;
};

/** The Store's content panel: an app's page, Discover, Sources or a list. */
export function StoreContent(p: Props) {
  if (p.detail) return <AppDetail id={p.detail} onOpenApp={p.onOpenApp} />;
  if (p.view.kind === "saved") return <SavedPage onOpenApp={p.onOpenApp} onNavigate={p.onNavigate} />;
  if (p.view.kind === "directory") {
    return (
      <Suspense fallback={<LoadingView label={t("common.loading")} />}>
        <AppDirectory view={p.view} onNavigate={p.onNavigate} onOpenApp={p.onOpenApp} />
      </Suspense>
    );
  }
  if (p.view.kind === "sources") return <SourcesPage sources={p.sources} onChanged={p.onSourcesChanged} />;
  if (p.view.kind !== "discover") {
    return <ListPage view={p.view} options={p.options} onOptions={p.onOptions} installed={p.installed} updates={p.updates} onOpenApp={p.onOpenApp} onManageSources={() => p.onNavigate({ kind: "sources" })} />;
  }
  if (p.home.failed) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={p.home.reload}>{t("common.retry")}</Button>} />;
  }
  if (!p.home.data) return <Skeleton cards />;
  return <DiscoverPage home={p.home.data} counts={p.counts} onOpenApp={p.onOpenApp} onNavigate={p.onNavigate} onRefreshed={p.home.reload} showCategories={p.showCategories} />;
}
