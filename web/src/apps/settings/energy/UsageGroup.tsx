import { Coins, Gauge } from "@/design/icons";
import { useCallback } from "react";
import { type EnergyRange, powerApi } from "@/api/power";
import { AppIcon, BarChart, ListGroup, ListRow, Segmented } from "@/design";
import { locale, t } from "@/i18n";
import { useResource } from "../useResource";
import { energyBars, formatKwh, formatMoney } from "./energyLogic";
import styles from "./Energy.module.css";

const RANGES: readonly EnergyRange[] = ["day", "week", "month", "year"];

export type UsageGroupProps = { range: EnergyRange; onRange: (range: EnergyRange) => void };

/** Energy chart for a day, week, month or year, with the total and its cost. */
export function UsageGroup({ range, onRange: setRange }: UsageGroupProps) {
  const load = useCallback(() => powerApi.energy(range), [range]);
  const energy = useResource(load);
  const data = energy.data?.range === range ? energy.data : null;
  const options = RANGES.map((value) => ({ value, label: t(`settings.energy.range.${value}`) }));

  return (
    <ListGroup
      title={<span className={styles.groupTitle}>{t("settings.energy.usage")}
        <Segmented label={t("settings.energy.usage")} options={options} value={range} onChange={setRange} /></span>}
      footer={energy.failed ? t("common.loadFailed") : undefined}
    >
      <li className={styles.chart}>
        {data ? (
          <BarChart label={t(`settings.energy.chart.${range}`)} data={energyBars(range, data.points, locale, data.utcOffset)} highlightLast
            formatValue={(kwh) => formatKwh(kwh, locale)} />
        ) : <div className={styles.chartPlaceholder} aria-hidden="true" />}
      </li>
      <ListRow leading={<AppIcon icon={Gauge} tone="green" size={30} />} title={t("settings.energy.total")}
        trailing={data ? formatKwh(data.totalKwh, locale) : "…"} />
      <ListRow leading={<AppIcon icon={Coins} tone="yellow" size={30} />} title={t("settings.energy.cost")}
        subtitle={data ? t("settings.energy.atTariff", { price: formatMoney(data.tariffPerKwh, data.currency, locale) }) : undefined}
        trailing={data ? formatMoney(data.cost, data.currency, locale) : "…"} />
    </ListGroup>
  );
}
