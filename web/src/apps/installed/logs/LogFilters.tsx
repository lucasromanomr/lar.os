import { Button, Menu, Select, type MenuItem, type SelectOption } from "@/design";
import { SlidersHorizontal } from "@/design/icons";
import { t } from "@/i18n";
import type { LevelFilter, LogFilters as Selection } from "./logRows";
import styles from "./LogToolbar.module.css";

type Props = {
  compact: boolean;
  journal?: boolean;
  services: readonly string[];
  value: Selection;
  onChange: (next: Selection) => void;
};

function menuItems<T extends string>(options: readonly SelectOption<T>[], value: T, onChange: (next: T) => void): MenuItem[] {
  return options.map((option) => ({ label: option.label, checked: value === option.value, onSelect: () => onChange(option.value) }));
}

/** Severity and source selectors with one menu in a narrow viewer window. */
export function LogFilters({ compact, journal, services, value, onChange }: Props) {
  const levels: SelectOption<LevelFilter>[] = [
    { value: "all", label: t("installed.logsAllLevels") },
    { value: "error", label: t("installed.logsOnlyErrors") },
    { value: "warn", label: t("installed.logsWarningsUp") },
    { value: "info", label: t("installed.logsInfoUp") },
    { value: "debug", label: t("installed.logsLevel.debug") },
  ];
  const sources = journal ? [
    { value: "", label: t("installed.logsAllOrigins") },
    { value: "app", label: t("settings.advanced.systemLogs.lar") },
    { value: "system", label: t("installed.logsSystem") },
  ] : [{ value: "", label: t("installed.logsAllServices") }, ...services.map((service) => ({ value: service, label: service }))];
  const hasSources = journal || services.length > 1;
  const setLevel = (level: LevelFilter) => onChange({ ...value, level });
  const setSource = (source: string) => onChange({ ...value, source });
  if (compact) {
    const items = menuItems(levels, value.level, setLevel);
    if (hasSources) items.push({ kind: "separator" }, ...menuItems(sources, value.source, setSource));
    const active = value.level !== "all" || value.source !== "";
    return <Menu align="end" items={items} trigger={
      <Button className={styles.filterButton} size="sm" variant={active ? "secondary" : "plain"} icon={<SlidersHorizontal aria-hidden="true" />}>
        {t("installed.logsFilters")}
      </Button>
    } />;
  }
  return (
    <div className={styles.filters}>
      <Select options={levels} value={value.level} onChange={setLevel} label={t("installed.logsLevel")} hideLabel />
      {hasSources && <Select options={sources} value={value.source} onChange={setSource} label={t(journal ? "installed.logsOrigin" : "installed.logsService")} hideLabel />}
    </div>
  );
}
