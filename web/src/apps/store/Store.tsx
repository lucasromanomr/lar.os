import { ChevronLeft, CircleAlert, PanelLeft } from "@/design/icons";
import { useMemo, useState } from "react";
import { appsApi, storeApi } from "@/api/apps";
import { Button, EmptyState, IconButton, PageHeader, SearchField, SplitView, useMediaQuery } from "@/design";
import { t } from "@/i18n";
import { useAppHost } from "../host";
import { AppDetail } from "./AppDetail";
import { AppListPage } from "./AppListPage";
import { DiscoverPage } from "./DiscoverPage";
import { InstalledContext } from "./installed";
import { categoryName, installedByStoreId, searchTerm } from "./logic";
import { Skeleton } from "./Skeleton";
import { StoreSidebar } from "./StoreSidebar";
import { useReloadOnAppChanges } from "@/lib/appJobs/useReloadOnAppChanges";
import { useAsync } from "@/lib/useAsync";
import { useDebounced } from "@/lib/useDebounced";
import { pageKey, type StoreView } from "./view";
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
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [picked, setPicked] = useState<StoreView>({ kind: "discover" });
  const [detail, setDetail] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const term = searchTerm(useDebounced(search, 300));

  const home = useAsync("home", storeApi.home);
  const installed = useAsync("installed", appsApi.overview);
  useReloadOnAppChanges(installed.reload);
  const installedMap = useMemo(() => installedByStoreId(installed.data?.apps ?? []), [installed.data]);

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
  const back = () => (detail ? setDetail(null) : navigate({ kind: "discover" }));
  const canGoBack = detail !== null || (stacked && view.kind !== "discover");

  const leading = canGoBack ? (
    <IconButton label={t("common.back")} onClick={back}>
      <ChevronLeft aria-hidden="true" />
    </IconButton>
  ) : stacked ? undefined : (
    <IconButton label={t("apps.store.toggleSidebar")} pressed={sidebarOpen} onClick={() => setSidebarOpen((v) => !v)} variant="ghost">
      <PanelLeft aria-hidden="true" />
    </IconButton>
  );
  const title =
    view.kind === "category" ? categoryName(view.name) : view.kind === "search" ? t("apps.store.resultsFor", { q: view.text }) : t("apps.store.discover");

  const sidebar = (
    <StoreSidebar view={view} categories={home.data?.categories ?? []} search={search} onSearch={onSearch} onNavigate={navigate} />
  );

  return (
    <InstalledContext.Provider value={installedMap}>
      <SplitView sidebar={sidebar} sidebarVisible={!stacked && sidebarOpen}
      onDismiss={() => setSidebarOpen(false)} dismissLabel={t("apps.store.toggleSidebar")}>
        <PageHeader
          leading={leading}
          title={detail ? "" : title}
          actions={stacked && !detail ? <SearchField value={search} onChange={onSearch} placeholder={t("apps.store.search")} clearLabel={t("common.clear")} className={styles.headerSearch} /> : undefined}
        />
        <div key={detail ? `app:${detail}` : pageKey(view)} className={detail ? styles.forward : styles.back}>
          {detail ? (
            <AppDetail id={detail} />
          ) : view.kind === "discover" ? (
            home.failed ? (
              <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={home.reload}>{t("common.retry")}</Button>} />
            ) : home.data ? (
              <DiscoverPage home={home.data} onOpenApp={setDetail} onOpenCategory={(name) => navigate({ kind: "category", name })} onRefreshed={home.reload} showCategories={stacked || !sidebarOpen} />
            ) : (
              <Skeleton cards />
            )
          ) : (
            <AppListPage query={view.kind === "category" ? { category: view.name } : { q: view.text }} onOpenApp={setDetail} />
          )}
        </div>
      </SplitView>
    </InstalledContext.Provider>
  );
}
