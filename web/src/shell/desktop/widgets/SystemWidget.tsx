import { Cpu } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import { Ring } from "@/design";
import { locale, t } from "@/i18n";
import { formatCelsius, usagePercent } from "@/lib/format";
import { Widget } from "./Widget";
import styles from "./Widgets.module.css";

/** Temperatures read as a share of 100 °C, where a Pi throttles well before. */
const HOT = 100;

function Gauge({ label, value, percent, color }: { label: string; value: string; percent: number | null; color: string }) {
  return (
    <div className={styles.gauge}>
      <Ring percent={percent ?? 0} label={label} size={44} thickness={5} color={color}>
        <span className={styles.gaugeValue}>{value}</span>
      </Ring>
      <span className={styles.gaugeLabel}>{label}</span>
    </div>
  );
}

/** CPU, memory and temperature as three small rings. */
export function SystemWidget({ metrics }: { metrics: SystemMetrics | null }) {
  const cpu = metrics?.cpu.totalPercent ?? null;
  const memory = metrics ? usagePercent(metrics.memory.usedBytes, metrics.memory.totalBytes) : null;
  const temp = metrics?.temperatureCelsius ?? null;
  const pct = (v: number | null) => (v === null ? "—" : String(Math.round(v)));
  return (
    <Widget icon={Cpu} tone="indigo" title={t("widgets.system")}>
      <div className={styles.gauges}>
        <Gauge label={t("monitor.cpu")} value={pct(cpu)} percent={cpu} color="var(--accent)" />
        <Gauge label={t("shell.mem")} value={pct(memory)} percent={memory} color="var(--swatch-purple)" />
        <Gauge label={t("widgets.temp")} value={temp === null ? "—" : formatCelsius(temp, locale).replace(/\s?°C$/, "°")} percent={temp === null ? null : (temp / HOT) * 100} color="var(--swatch-orange)" />
      </div>
    </Widget>
  );
}
