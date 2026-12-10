import { Cpu } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import { ProgressBar } from "@/design";
import { locale, t } from "@/i18n";
import { formatCelsius, formatPercent, usagePercent } from "@/lib/format";
import { Widget } from "./Widget";
import styles from "./Widgets.module.css";

function Row({ label, value, percent }: { label: string; value: string; percent: number | null }) {
  return (
    <div className={styles.meterRow}>
      <div className={styles.meterHead}>
        <span>{label}</span>
        <span className="tabular">{value}</span>
      </div>
      <ProgressBar percent={percent ?? 0} label={label} />
    </div>
  );
}

/** CPU, memory and temperature as three short bars. */
export function SystemWidget({ metrics }: { metrics: SystemMetrics | null }) {
  const cpu = metrics?.cpu.totalPercent ?? null;
  const memory = metrics ? usagePercent(metrics.memory.usedBytes, metrics.memory.totalBytes) : null;
  const temp = metrics?.temperatureCelsius ?? null;
  return (
    <Widget icon={Cpu} tone="indigo" title={t("widgets.system")}>
      <Row label={t("monitor.cpu")} value={cpu === null ? "—" : formatPercent(cpu, locale)} percent={cpu} />
      <Row label={t("monitor.memory")} value={memory === null ? "—" : formatPercent(memory, locale)} percent={memory} />
      <Row label={t("monitor.temperature")} value={temp === null ? "—" : formatCelsius(temp, locale)} percent={temp} />
    </Widget>
  );
}
