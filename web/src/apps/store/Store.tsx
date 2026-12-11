import { ChevronLeft, PanelLeft } from "@/design/icons";
import { useMemo, useState } from "react";
import { appsApi, storeApi } from "@/api/apps";
import { jobsApi } from "@/api/appJobs";
import { IconButton, PageHeader, SearchField, SplitView, useMediaQuery, useSidebarOpen, useTitleSlot } from "@/design";
import { t } from "@/i18n";
import { useAppHost } from "../host";
import { DEFAULT_OPTIONS, storeInstalledCount, updatesByStoreId, type ListOptions } from "./filters";
import { InstalledContext, SourcesContext, UpdatesContext } from "./installed";
import { categoryName, installedByStoreId, searchTerm } from "./logic";
import { StoreSidebar } from "./StoreSidebar";
import { useReloadOnAppChanges } from "@/lib/appJobs/useReloadOnAppChanges";
import { useAsync } from "@/lib/useAsync";
import { useDebounced } from "@/lib/useDebounced";
import { pageKey, type StoreView } from "./view";
import { sourcesById } from "./sources/knownStores";
import { StoreContent } from "./StoreContent";
import { storeAppRequests } from "./openStoreApp";
import styles from "./Store.module.css";

/**
 * The app store: a sidebar with search and categories, and a content panel with Discover, a
 * category, search results or an app's page. On a phone the sidebar is replaced by a search
 * field in the header and the category list on Discover.
 */
export function Store() {
  const host = useAppHost();
  const phone = useMediaQuery("(max-width: 640px)");
  const stacked = host.layout === "screen" && phone;
  const [sidebarOpen, setSidebarOpen, toggleSidebar] = useSidebarOpen("store");
  // In a window the toggle lives in the title bar; full screen, the header brings the sidebar back.
  const titleSlot = useTitleSlot();
  const [picked, setPicked] = useState<StoreView>({ kind: "discover" });
  const [detail, setDetail] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [options, setOptions] = useState<ListOptions>(DEFAULT_OPTIONS);
  const term = searchTerm(useDebounced(search, 300));

  const home = useAsync("home", storeApi.home);
  const installed = useAsync("installed", appsApi.overview);
  const updates = useAsync("updates", jobsApi.updates);
  const sources = useAsync("sources", storeApi.sources);
  // Bumped when the sources change, so open lists ask the server again.
  const [catalogRound, setCatalogRound] = useState(0);
  const onSourcesChanged = () => (sources.reload(), home.reload(), setCatalogRound((n) => n + 1));
  const sourceMap = useMemo(() => sourcesById(sources.data ?? []), [sources.data]);
  useReloadOnAppChanges(installed.reload);
  useReloadOnAppChanges(updates.reload);
  const installedApps = installed.data?.apps;
  const installedMap = useMemo(() => installedByStoreId(installedApps ?? []), [installedApps]);
  const updateMap = useMemo(() => updatesByStoreId(installedApps ?? [], updates.data ?? []), [installedApps, updates.data]);
  const counts = { installed: storeInstalledCount(installedApps ?? []), updates: updateMap.size };

  // Typing a search replaces whatever was picked until the field is cleared.
  const view: StoreView = term ? { kind: "search", text: term } : picked;

  const onSearch = (text: string) => {
    setSearch(text);
    setDetail(null);
  };
  const navigate = (next: StoreView) => {
    setSearch("");
    setDetail(null);
    setPicked(next);
  };
  // The global search asks for an app's page: show it over whatever list is picked.
  storeAppRequests.useRequests(setDetail);
  const back = () => (detail ? setDetail(null) : navigate({ kind: "discover" }));
  const canGoBack = detail !== null || (stacked && view.kind !== "discover");

  const leading = canGoBack ? (
    <IconButton label={t("common.back")} onClick={back}>
      <ChevronLeft aria-hidden="true" />
    </IconButton>
  ) : stacked || sidebarOpen || titleSlot ? undefined : (
    <IconButton label={t("common.showSidebar")} pressed={false} onClick={toggleSidebar} variant="ghost">
      <PanelLeft aria-hidden="true" />
    </IconButton>
  );
  const title = viewTitle(view);

  const sidebar = (
    <StoreSidebar view={view} categories={home.data?.categories ?? []} counts={counts} search={search} onSearch={onSearch} onNavigate={navigate} />
  );

  return (
    <InstalledContext.Provider value={installedMap}>
    <UpdatesContext.Provider value={updateMap}>
    <SourcesContext.Provider value={sourceMap}>
      <SplitView sidebar={sidebar} sidebarVisible={!stacked && sidebarOpen}
      onDismiss={() => setSidebarOpen(false)} dismissLabel={t("apps.store.toggleSidebar")} sidebarToggle={stacked ? undefined : { label: t("common.hideSidebar"), showLabel: t("common.showSidebar"), onToggle: toggleSidebar }}>
        <PageHeader
          leading={leading}
          title={detail ? "" : title}
          actions={stacked && !detail ? <SearchField value={search} onChange={onSearch} placeholder={t("apps.store.search")} clearLabel={t("common.clear")} className={styles.headerSearch} /> : undefined}
        />
        <div key={detail ? `app:${detail}` : `${pageKey(view)}:${catalogRound}`} className={detail ? styles.forward : styles.back}>
          <StoreContent
            view={view}
            detail={detail}
            home={home}
            sources={sources.data}
            counts={counts}
            options={options}
            onOptions={setOptions}
            installed={installedMap}
            updates={updateMap}
            showCategories={stacked || !sidebarOpen}
            onOpenApp={setDetail}
            onNavigate={navigate}
            onSourcesChanged={onSourcesChanged}
          />
        </div>
      </SplitView>
    </SourcesContext.Provider>
    </UpdatesContext.Provider>
    </InstalledContext.Provider>
  );
}

const LIST_TITLES = { all: "apps.store.all", installed: "apps.store.installed", updates: "apps.store.updates", sources: "apps.store.sources", discover: "apps.store.discover" } as const;

/** The header title of a view. */
function viewTitle(view: StoreView): string {
  if (view.kind === "category") return categoryName(view.name);
  if (view.kind === "search") return t("apps.store.resultsFor", { q: view.text });
  return t(LIST_TITLES[view.kind]);
}
