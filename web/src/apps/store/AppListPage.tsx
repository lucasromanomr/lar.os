import { CircleAlert, SearchX } from "@/design/icons";
import { storeApi, type StoreQuery } from "@/api/apps";
import { Button, EmptyState } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { AppGrid } from "./AppTile";
import type { ListOptions } from "./filters";
import { ListOptionsBar } from "./ListOptionsBar";
import { Skeleton } from "./Skeleton";
import { useAsync } from "@/lib/useAsync";
import styles from "./Store.module.css";

type Props = {
  /** Category or search text; empty for every app. */
  query: Pick<StoreQuery, "category" | "q">;
  options: ListOptions;
  onOptions: (options: ListOptions) => void;
  /** Keeps only these store ids (Installed, Updates). */
  only?: ReadonlySet<string>;
  /** Text when nothing is left; defaults to the search or category wording. */
  emptyKey?: MessageKey;
  onOpenApp: (id: string) => void;
};

/** A list of store apps (a category, a search, every app or a subset) with its sort options. */
export function AppListPage({ query, options, onOptions, only, emptyKey, onOpenApp }: Props) {
  const full: StoreQuery = { ...query, ...(options.allArchitectures || only ? { arch: "all" } : {}), ...(options.sort === "updated" ? { sort: "updated" } : {}), ...(options.source ? { source: options.source } : {}) };
  const list = useAsync(JSON.stringify(full), () => storeApi.apps(full));
  const apps = only ? list.data?.filter((a) => only.has(a.id)) : list.data;
  let body;
  if (list.failed) {
    body = <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={list.reload}>{t("common.retry")}</Button>} />;
  } else if (!apps) {
    body = <Skeleton />;
  } else if (apps.length === 0) {
    body = <EmptyState icon={SearchX} title={t(emptyKey ?? (query.q ? "apps.store.noResults" : "apps.store.emptyCategory"))} />;
  } else {
    body = <AppGrid apps={apps} onOpen={onOpenApp} />;
  }
  return (
    <div className={styles.page}>
      <ListOptionsBar options={options} onChange={onOptions} hideArch={only !== undefined} />
      {body}
    </div>
  );
}
