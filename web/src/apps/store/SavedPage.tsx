// Resolve the saved recipes in one catalog request, including apps for other processors.
import { storeApi } from "@/api/apps";
import { Button, EmptyState, ListGroup, ListRow } from "@/design";
import { CircleAlert, FolderPin } from "@/design/icons";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { AppGrid } from "./AppTile";
import { sameRecipe, useSavedApps } from "./SavedApps";
import { Skeleton } from "./Skeleton";
import type { StoreView } from "./view";
import styles from "./Store.module.css";

type Props = { onOpenApp: (id: string) => void; onNavigate: (view: StoreView) => void };

/** A saved app keeps its place after installation. Removing it only changes this list. */
export function SavedPage(props: Props) {
  const { items } = useSavedApps();
  if (items.length) return <SavedList {...props} />;
  return (
    <EmptyState icon={FolderPin} title={t("apps.store.saved.empty")} description={t("apps.store.saved.hint")}
      actions={<Button onClick={() => props.onNavigate({ kind: "all" })}>{t("apps.store.all")}</Button>} />
  );
}

function SavedList({ onOpenApp, onNavigate }: Props) {
  const { items, toggle } = useSavedApps();
  const list = useAsync("saved", () => storeApi.apps({ arch: "all" }));
  if (list.failed) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={list.reload}>{t("common.retry")}</Button>} />;
  }
  if (!list.data) return <Skeleton />;
  const catalog = new Map(list.data.map((app) => [app.id, app]));
  const available = [];
  const missing = [];
  for (const recipe of items) {
    const app = catalog.get(recipe.id);
    if (app && sameRecipe(app, recipe)) available.push(app);
    else missing.push(recipe);
  }
  return (
    <div className={styles.page}>
      {available.length > 0 && <AppGrid apps={available} onOpen={onOpenApp} />}
      {missing.length > 0 && (
        <ListGroup title={t("apps.store.saved.unavailable")} footer={
          <Button variant="plain" onClick={() => onNavigate({ kind: "sources" })}>{t("apps.store.filters.manageSources")}</Button>
        }>
          {missing.map((app) => (
            <ListRow key={app.storeId + ":" + app.id} title={app.id} subtitle={app.storeId}
              trailing={<Button size="sm" aria-label={t("apps.store.saved.removeNamed", { name: app.id })}
                onClick={() => toggle(app)}>{t("apps.store.saved.remove")}</Button>} />
          ))}
        </ListGroup>
      )}
    </div>
  );
}
