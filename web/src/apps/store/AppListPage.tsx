import { SELECTION } from "./selection";
import { useContext } from "react";
import { CircleAlert, SearchX } from "@/design/icons";
import { storeApi, type StoreQuery } from "@/api/apps";
import { Button, EmptyState } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { AppGrid } from "./AppTile";
import { DEFAULT_OPTIONS, activeFilterCount, keepListed, serverQuery, type ListOptions } from "./filters";
import { InstalledContext, SourcesContext } from "./installed";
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
  /** Opens the Sources page (from the Filters menu). */
  onManageSources?: () => void;
};

/** A list of store apps (a category, a search, every app or a subset) with its sort options. */
export function AppListPage({ query, options, onOptions, only, emptyKey, onOpenApp, onManageSources }: Props) {
  const sources = useContext(SourcesContext);
  const builtinId = sources.has(SELECTION) ? SELECTION : [...sources.values()].find((s) => s.builtin)?.id;
  const installed = useContext(InstalledContext);
  const full: StoreQuery = { ...query, ...serverQuery(options, builtinId, only !== undefined) };
  const list = useAsync(JSON.stringify(full), () => storeApi.apps(full));
  // Installed and Updates lists are made of installed apps, so "hide installed" can't apply there.
  const listed = list.data && keepListed(list.data, only ? { ...options, hideInstalled: false } : options, builtinId, new Set(installed.keys()));
  const apps = only ? listed?.filter((a) => only.has(a.id)) : listed;
  let body;
  if (list.failed) {
    body = <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={list.reload}>{t("common.retry")}</Button>} />;
  } else if (!apps) {
    body = <Skeleton />;
  } else if (apps.length === 0 && activeFilterCount(options) > 0) {
    const clear = () => onOptions({ ...options, origin: DEFAULT_OPTIONS.origin, noSystemAccess: false, hideInstalled: false });
    body = <EmptyState icon={SearchX} title={t("apps.store.filters.empty")} actions={<Button onClick={clear}>{t("apps.store.filters.clear")}</Button>} />;
  } else if (apps.length === 0) {
    body = <EmptyState icon={SearchX} title={t(emptyKey ?? (query.q ? "apps.store.noResults" : "apps.store.emptyCategory"))} />;
  } else {
    body = <AppGrid apps={apps} onOpen={onOpenApp} />;
  }
  return (
    <div className={styles.page}>
      <ListOptionsBar options={options} onChange={onOptions} hideArch={only !== undefined} onManageSources={onManageSources} />
      {body}
    </div>
  );
}
