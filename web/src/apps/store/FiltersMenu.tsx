import { Button, Menu, type MenuItem } from "@/design";
import { SlidersHorizontal } from "@/design/icons";
import { t } from "@/i18n";
import { DEFAULT_OPTIONS, activeFilterCount, type ListOptions, type StoreOrigin } from "./filters";
import styles from "./Store.module.css";

type Props = {
  options: ListOptions;
  onChange: (options: ListOptions) => void;
  /** Lists of installed apps can't hide installed apps. */
  installedList?: boolean;
  /** Opens the Sources page; the menu's way to add more stores. */
  onManageSources?: () => void;
};

const ORIGINS: readonly StoreOrigin[] = ["all", "official", "thirdParty"];

/**
 * The "Filters" button above a list: which kind of store (official or added by the user),
 * leaving out apps that ask for system access or are already installed, and a way to the
 * Sources page. Its label counts the filters that are on.
 */
export function FiltersMenu({ options, onChange, installedList, onManageSources }: Props) {
  const count = activeFilterCount({ ...options, hideInstalled: options.hideInstalled && !installedList });
  const set = (patch: Partial<ListOptions>) => onChange({ ...options, ...patch });
  const items: MenuItem[] = [
    ...ORIGINS.map((origin) => ({ label: t(`apps.store.filters.origin.${origin}`), checked: options.origin === origin, keepOpen: true, onSelect: () => set({ origin, source: "" }) })),
    { kind: "separator" },
    { label: t("apps.store.filters.noSystemAccess"), checked: options.noSystemAccess, keepOpen: true, onSelect: () => set({ noSystemAccess: !options.noSystemAccess }) },
    ...(installedList ? [] : [{ label: t("apps.store.filters.hideInstalled"), checked: options.hideInstalled, keepOpen: true, onSelect: () => set({ hideInstalled: !options.hideInstalled }) }]),
  ];
  const tail: MenuItem[] = [
    ...(count > 0 ? [{ label: t("apps.store.filters.clear"), onSelect: () => set({ origin: DEFAULT_OPTIONS.origin, noSystemAccess: false, hideInstalled: false }) }] : []),
    ...(onManageSources ? [{ label: t("apps.store.filters.manageSources"), onSelect: onManageSources }] : []),
  ];
  if (tail.length > 0) items.push({ kind: "separator" }, ...tail);
  return (
    <Menu
      items={items}
      trigger={
        <Button size="sm" variant={count > 0 ? "primary" : "secondary"} icon={<SlidersHorizontal aria-hidden="true" />} className={styles.filtersButton}>
          {count > 0 ? t("apps.store.filters.on", { count }) : t("apps.store.filters")}
        </Button>
      }
    />
  );
}
