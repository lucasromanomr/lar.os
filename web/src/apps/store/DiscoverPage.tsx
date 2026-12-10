import { CloudOff, RefreshCw } from "@/design/icons";
import { useState } from "react";
import { storeApi, type StoreHomeDto } from "@/api/apps";
import { Button, EmptyState, Section } from "@/design";
import { t } from "@/i18n";
import { AppGrid } from "./AppTile";
import { CategoryChips } from "./CategoryChips";
import { FeaturedShelf } from "./FeaturedCard";
import styles from "./Store.module.css";

type Props = {
  home: StoreHomeDto;
  onOpenApp: (id: string) => void;
  onOpenCategory: (name: string) => void;
  onRefreshed: () => void;
  /** Shows the category list here, for layouts without the sidebar (iPhone). */
  showCategories: boolean;
};

/** Front page: on phones the categories as chips, then featured cards and recommended apps. */
export function DiscoverPage({ home, onOpenApp, onOpenCategory, onRefreshed, showCategories }: Props) {
  if (home.fetchedAt === null) return <NeverFetched onRefreshed={onRefreshed} />;
  return (
    <div className={styles.page}>
      {showCategories && <CategoryChips categories={home.categories} onOpen={onOpenCategory} />}
      {home.featured.length > 0 && <FeaturedShelf apps={home.featured} onOpen={onOpenApp} />}
      {home.recommended.length > 0 && (
        <Section inset={false} title={t("apps.store.recommended")}>
          <AppGrid apps={home.recommended} onOpen={onOpenApp} />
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
