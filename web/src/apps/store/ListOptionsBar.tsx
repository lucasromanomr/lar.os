import { Segmented, Toggle } from "@/design";
import { t } from "@/i18n";
import type { ListOptions, StoreSort } from "./filters";
import styles from "./Store.module.css";

type Props = {
  options: ListOptions;
  onChange: (options: ListOptions) => void;
  /** Lists of installed apps show every processor anyway. */
  hideArch?: boolean;
};

/** Above a list: order by name or by latest update, and whether apps for other processors show. */
export function ListOptionsBar({ options, onChange, hideArch }: Props) {
  const sorts = [
    { value: "name", label: t("apps.store.sort.name") },
    { value: "updated", label: t("apps.store.sort.updated") },
  ] as const;
  return (
    <div className={styles.options}>
      <Segmented<StoreSort> label={t("apps.store.sort")} options={sorts} value={options.sort} onChange={(sort) => onChange({ ...options, sort })} />
      {!hideArch && (
      <label className={styles.archToggle}>
        <span>{t("apps.store.showOtherArch")}</span>
        <Toggle label={t("apps.store.showOtherArch")} checked={options.allArchitectures} onChange={(allArchitectures) => onChange({ ...options, allArchitectures })} />
      </label>
      )}
    </div>
  );
}
