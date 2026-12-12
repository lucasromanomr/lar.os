import { SourcesContext } from "./installed";
import { SELECTION } from "./selection";
import { CloudOff, RefreshCw } from "@/design/icons";
import { lazy, Suspense, useContext, useRef, useState } from "react";
import { storeApi, type StoreHomeDto } from "@/api/apps";
import { Button, EmptyState, LoadingView, Section } from "@/design";
import { t } from "@/i18n";
import { AppGrid } from "./AppTile";
import { CategoryChips } from "./CategoryChips";
import { FeaturedShelf } from "./FeaturedCard";
import type { StoreView } from "./view";
import styles from "./Store.module.css";

const AppDirectory = lazy(() => import("./AppDirectory").then((module) => ({ default: module.AppDirectory })));

type Props = {
  home: StoreHomeDto;
  /** How many installed apps came from the store, and how many have an update waiting. */
  counts: { installed: number; updates: number };
  onOpenApp: (id: string) => void;
  onNavigate: (view: StoreView) => void;
  onRefreshed: () => void;
  /** Shows the category list here, for layouts without the sidebar (iPhone). */
  showCategories: boolean;
};

/** On a phone the shelf is one long column, so it shows fewer apps. */
const PHONE_RECENT = 6;

/** Front page: on phones the lists and categories as chips, then featured cards, recommended and recently updated apps. */
export function DiscoverPage({ home, counts, onOpenApp, onNavigate, onRefreshed, showCategories }: Props) {
  const [browsing, setBrowsing] = useState(false);
  const opener = useRef<HTMLButtonElement>(null);
  const sources = useContext(SourcesContext);
  const local = home.featured.filter((app) => app.storeId === SELECTION);
  const highlights = local.filter((app) => app.id === "laros--excalidraw" || app.id === "laros--memos");
  const more = local.filter((app) => !highlights.includes(app));
  const community = home.featured.filter((app) => app.storeId !== SELECTION);
  const waiting = home.fetchedAt === null && [...sources.values()].some((s) => s.enabled && s.id !== SELECTION);
  return (
    <div className={styles.page}>
      {showCategories && <CategoryChips categories={home.categories} counts={counts} onNavigate={onNavigate} />}
      {local.length > 0 && (
        <Section inset={false} title={t("apps.store.selection")} action={
          <Button variant="plain" size="sm" onClick={(event) => { opener.current = event.currentTarget; setBrowsing(true); }}>{t("apps.store.directory")}</Button>
        }>
          {highlights.length > 0 && <FeaturedShelf apps={highlights} onOpen={onOpenApp} />}
          {more.length > 0 && <AppGrid apps={more} onOpen={onOpenApp} />}
          {browsing && (
            <Suspense fallback={<LoadingView label={t("common.loading")} />}>
              <AppDirectory onClose={() => { setBrowsing(false); opener.current?.focus(); }} />
            </Suspense>
          )}
        </Section>
      )}
      {community.length > 0 && (
        <Section inset={false} title={t("apps.store.known.builtin")}>
          <FeaturedShelf apps={community} onOpen={onOpenApp} />
        </Section>
      )}
      {(waiting || (home.fetchedAt === null && !local.length)) && <NeverFetched onRefreshed={onRefreshed} />}
      {home.recommended.length > 0 && (
        <Section inset={false} title={t("apps.store.recommended")}>
          <AppGrid apps={home.recommended} onOpen={onOpenApp} />
        </Section>
      )}
      {home.recentlyUpdated.length > 0 && (
        <Section inset={false} title={t("apps.store.recentlyUpdated")}>
          <AppGrid apps={showCategories ? home.recentlyUpdated.slice(0, PHONE_RECENT) : home.recentlyUpdated} onOpen={onOpenApp} />
        </Section>
      )}
    </div>
  );
}

/** No catalog was ever downloaded (first start without internet). */
function NeverFetched({ onRefreshed }: { onRefreshed: () => void }) {
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const refresh = () => {
    setBusy(true);
    storeApi.refresh().then(
      () => (setBusy(false), onRefreshed()),
      () => (setFailed(true), setBusy(false)),
    );
  };
  return (
    <EmptyState
      icon={CloudOff}
      title={t("apps.store.noCatalog")}
      description={t(failed ? "apps.store.refreshFailed" : "apps.store.noCatalogHint")}
      actions={
        <Button variant="primary" icon={<RefreshCw aria-hidden="true" />} disabled={busy} onClick={refresh}>
          {t("apps.store.refresh")}
        </Button>
      }
    />
  );
}
