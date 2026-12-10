import { CloudOff, RefreshCw } from "@/design/icons";
import { useState } from "react";
import { storeApi, type StoreHomeDto } from "@/api/apps";
import { AppIcon, Button, EmptyState, Section } from "@/design";
import { t } from "@/i18n";
import { AppGrid } from "./AppTile";
import { FeaturedCard } from "./FeaturedCard";
import { categoryGlyph, categoryName } from "./logic";
import styles from "./Store.module.css";

type Props = {
  home: StoreHomeDto;
  onOpenApp: (id: string) => void;
  onOpenCategory: (name: string) => void;
  onRefreshed: () => void;
  /** Shows the category list here, for layouts without the sidebar (iPhone). */
  showCategories: boolean;
};

/** Front page: featured cards, recommended apps and, on phones, the categories. */
export function DiscoverPage({ home, onOpenApp, onOpenCategory, onRefreshed, showCategories }: Props) {
  if (home.fetchedAt === null) return <NeverFetched onRefreshed={onRefreshed} />;
  return (
    <div className={styles.page}>
      {home.featured.length > 0 && (
        <div className={styles.featuredRow}>
          {home.featured.map((app) => (
            <FeaturedCard key={app.id} app={app} onOpen={onOpenApp} />
          ))}
        </div>
      )}
      {home.recommended.length > 0 && (
        <Section inset={false} title={t("apps.store.recommended")}>
          <AppGrid apps={home.recommended} onOpen={onOpenApp} />
        </Section>
      )}
      {showCategories && (
        <Section inset={false} title={t("apps.store.categories")}>
          <ul className={styles.categoryList}>
            {home.categories.map((c) => {
              const glyph = categoryGlyph(c.name);
              return (
                <li key={c.name}>
                  <button type="button" className={`${styles.categoryChip} sq`} onClick={() => onOpenCategory(c.name)}>
                    <AppIcon icon={glyph.icon} tone={glyph.tone} size={30} />
                    <span>{categoryName(c.name)}</span>
                    <span className={styles.count}>{c.count}</span>
                  </button>
                </li>
              );
            })}
          </ul>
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
