import { useRef } from "react";
import { Button, SearchField, Select } from "@/design";
import { locale, t } from "@/i18n";
import { type AppFilter, initialFilter, states } from "./filterInstalled";
import styles from "./Installed.module.css";

type Props = {
  value: AppFilter;
  onChange: (value: AppFilter) => void;
  count: number;
  total: number;
};

/** List controls shared by the sidebar and phone. Clearing a filter must not dismiss a floating sidebar. */
export function AppFilters({ value, onChange, count, total }: Props) {
  const controls = useRef<HTMLDivElement>(null);
  const filtered = value.query !== "" || value.state !== "all";
  if (!total && !filtered) return null;
  const reset = () => {
    controls.current?.querySelector("input")?.focus();
    onChange(initialFilter);
  };
  return (
    <div role="presentation" ref={controls} className={styles.filters} onClick={(event) => event.stopPropagation()}>
      <SearchField placeholder={t("installed.filter.search")} clearLabel={t("common.clear")}
        value={value.query} onChange={(query) => onChange({ ...value, query })} />
      <Select label={t("installed.filter.state")} hideLabel value={value.state}
        options={states.map((state) => ({ value: state, label: t(`installed.filter.${state}`) }))}
        onChange={(state) => onChange({ ...value, state })} />
      {filtered && <span role="status" className={styles.muted}>{count
        ? t("installed.filter.count", { count: count.toLocaleString(locale), total: total.toLocaleString(locale) })
        : t("installed.filter.empty")}</span>}
      {!count && <Button size="sm" onClick={reset}>{t("installed.filter.reset")}</Button>}
    </div>
  );
}
