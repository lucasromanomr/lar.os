import { storeApi } from "@/api/apps";
import { Button, EmptyState, SearchField, Section, Select } from "@/design";
import { CircleAlert } from "@/design/icons";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { AppTile } from "./AppTile";
import { DeviceGuide } from "./devices/DeviceGuide";
import { guideFor } from "./devices/guides";
import { directoryApps, projectFor } from "./directoryApps";
import { categoryName } from "./logic";
import { SELECTION } from "./selection";
import { Skeleton } from "./Skeleton";
import type { StoreView } from "./view";
import styles from "./Directory.module.css";
import store from "./Store.module.css";
import tile from "./Tile.module.css";

type Props = {
  view: Extract<StoreView, { kind: "directory" }>;
  onNavigate: (view: StoreView) => void;
  onOpenApp: (id: string) => void;
};

/** More apps uses the same product page and job controls as every other Store list. */
export function AppDirectory({ view, onNavigate, onOpenApp }: Props) {
  const list = useAsync("directory", () => storeApi.apps({ source: SELECTION, arch: "all" }));
  if (list.failed) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={list.reload}>{t("common.retry")}</Button>} />;
  }
  if (!list.data) return <Skeleton />;
  const { count, shown, categories, groups } = directoryApps(list.data, view.query, view.category);
  const title = view.query || view.category
    ? t("apps.store.directory.results", { shown, count })
    : t("apps.store.directory.title", { count });
  const options = categories.map((value) => ({ value, label: categoryName(value) }));
  return (
    <div className={store.page}>
      <Section inset={false} title={<span aria-live="polite">{title}</span>}>
        <div className={styles.controls}>
          <SearchField value={view.query} onChange={(query) => onNavigate({ ...view, query })}
            placeholder={t("apps.store.directory.search")} clearLabel={t("common.clear")} />
          <Select label={t("apps.store.category")} hideLabel value={view.category} onChange={(category) => onNavigate({ ...view, category })}
            options={[{ value: "", label: t("apps.store.directory.categories") }, ...options]} />
        </div>
      </Section>
      {groups.length === 0 && <p role="status">{t("apps.store.noResults")}</p>}
      {groups.map(([category, apps]) => (
        <Section key={category} inset={false} title={view.category ? undefined : categoryName(category)}>
          <ul className={tile.grid}>
            {apps.map((app, index) => {
              const guide = guideFor(projectFor(app)?.repo ?? "");
              return (
                <AppTile key={app.id} app={app} index={index} onOpen={onOpenApp}>
                  {guide && <DeviceGuide project={app.name} guide={guide} onOpenApp={onOpenApp} />}
                </AppTile>
              );
            })}
          </ul>
        </Section>
      ))}
    </div>
  );
}
