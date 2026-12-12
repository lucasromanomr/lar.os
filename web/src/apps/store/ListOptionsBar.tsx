import { sourceName } from "./selection";
import { useContext } from "react";
import { Segmented, Select, Toggle } from "@/design";
import { t } from "@/i18n";
import { SourcesContext } from "./installed";
import { FiltersMenu } from "./FiltersMenu";
import type { ListOptions, StoreSort } from "./filters";
import styles from "./Store.module.css";

type Props = {
  options: ListOptions;
  onChange: (options: ListOptions) => void;
  /** Lists of installed apps show every processor and every installed app anyway. */
  hideArch?: boolean;
  /** Opens the Sources page (from the Filters menu). */
  onManageSources?: () => void;
};

/**
 * Above a list: order by name or by latest update, which store, the Filters menu (official or
 * added stores, system access, installed apps) and whether apps for other processors show.
 */
export function ListOptionsBar({ options, onChange, hideArch, onManageSources }: Props) {
  const enabled = [...useContext(SourcesContext).values()].filter((s) => s.enabled);
  const sorts = [
    { value: "name", label: t("apps.store.sort.name") },
    { value: "updated", label: t("apps.store.sort.updated") },
  ] as const;
  return (
    <div className={styles.options}>
      <div className={styles.optionsStart}>
        <Segmented<StoreSort> label={t("apps.store.sort")} options={sorts} value={options.sort} onChange={(sort) => onChange({ ...options, sort })} />
        {enabled.length > 0 && (
          <Select
            label={t("apps.store.sources.filter")}
            hideLabel
            className={styles.sourceSelect}
            value={enabled.some((s) => s.id === options.source) ? options.source : ""}
            options={[{ value: "", label: t("apps.store.sources.all") }, ...enabled.map((s) => ({ value: s.id, label: sourceName(s) }))]}
            onChange={(source) => onChange({ ...options, source, origin: "all" })}
          />
        )}
        <FiltersMenu options={options} onChange={onChange} installedList={hideArch} onManageSources={onManageSources} />
      </div>
      {!hideArch && (
        <label className={styles.archToggle}>
          <span>{t("apps.store.showOtherArch")}</span>
          <Toggle label={t("apps.store.showOtherArch")} checked={options.allArchitectures} onChange={(allArchitectures) => onChange({ ...options, allArchitectures })} />
        </label>
      )}
    </div>
  );
}
