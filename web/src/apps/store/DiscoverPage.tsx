import { CloudOff, RefreshCw } from "@/design/icons";
import { useState } from "react";
import { storeApi, type StoreHomeDto } from "@/api/apps";
import { Button, EmptyState, Section } from "@/design";
import { t } from "@/i18n";
import { AppGrid } from "./AppTile";
import { CategoryChips } from "./CategoryChips";
import { FeaturedShelf } from "./FeaturedCard";
import type { StoreView } from "./view";
import styles from "./Store.module.css";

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
  if (home.fetchedAt === null) return <NeverFetched onRefreshed={onRefreshed} />;
  return (
    <div className={styles.page}>
      {showCategories && <CategoryChips categories={home.categories} counts={counts} onNavigate={onNavigate} />}
      {home.featured.length > 0 && <FeaturedShelf apps={home.featured} onOpen={onOpenApp} />}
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
      () => onRefreshed(),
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
