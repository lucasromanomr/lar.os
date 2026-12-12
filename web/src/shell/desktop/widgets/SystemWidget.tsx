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
      <Ring className={styles.gaugeRing} percent={percent ?? 0} label={label} size={44} thickness={5} color={color}>
        <span className={styles.gaugeValue}>{value}</span>
      </Ring>
      <span className={styles.gaugeLabel}>{label}</span>
    </div>
  );
}

type Props = {
  metrics: SystemMetrics | null;
  /** Rings to draw, in this order; all three by default (the home screen lets people pick). */
  show?: ReadonlyArray<"cpu" | "memory" | "temperature">;
};

/** CPU, memory and temperature as small rings. */
export function SystemWidget({ metrics, show = ["cpu", "memory", "temperature"] }: Props) {
  const cpu = metrics?.cpu.totalPercent ?? null;
  const memory = metrics ? usagePercent(metrics.memory.usedBytes, metrics.memory.totalBytes) : null;
  const temp = metrics?.temperatureCelsius ?? null;
  const pct = (v: number | null) => (v === null ? "—" : String(Math.round(v)));
  return (
    <Widget icon={Cpu} tone="indigo" title={t("widgets.system")}>
      <div className={styles.gauges}>
        {show.includes("cpu") && <Gauge label={t("monitor.cpu")} value={pct(cpu)} percent={cpu} color="var(--accent)" />}
        {show.includes("memory") && <Gauge label={t("shell.mem")} value={pct(memory)} percent={memory} color="var(--swatch-purple)" />}
        {show.includes("temperature") && (
          <Gauge label={t("widgets.temp")} value={temp === null ? "—" : formatCelsius(temp, locale).replace(/\s?°C$/, "°")} percent={temp === null ? null : (temp / HOT) * 100} color="var(--swatch-orange)" />
        )}
      </div>
    </Widget>
  );
}
