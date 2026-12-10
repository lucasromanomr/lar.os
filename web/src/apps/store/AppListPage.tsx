import { CircleAlert, SearchX } from "@/design/icons";
import { storeApi, type StoreQuery } from "@/api/apps";
import { Button, EmptyState } from "@/design";
import { t } from "@/i18n";
import { AppGrid } from "./AppTile";
import { Skeleton } from "./Skeleton";
import { useAsync } from "@/lib/useAsync";
import styles from "./Store.module.css";

/** Apps of one category, or the results of a search. */
export function AppListPage({ query, onOpenApp }: { query: StoreQuery; onOpenApp: (id: string) => void }) {
  const list = useAsync(`${query.category ?? ""}|${query.q ?? ""}`, () => storeApi.apps(query));
  if (list.failed) {
    return (
      <EmptyState
        icon={CircleAlert}
        title={t("common.loadFailed")}
        actions={<Button onClick={list.reload}>{t("common.retry")}</Button>}
      />
    );
  }
  if (!list.data) return <Skeleton />;
  if (list.data.length === 0) {
    return <EmptyState icon={SearchX} title={t(query.q ? "apps.store.noResults" : "apps.store.emptyCategory")} />;
  }
  return (
    <div className={styles.page}>
      <AppGrid apps={list.data} onOpen={onOpenApp} />
    </div>
  );
}
