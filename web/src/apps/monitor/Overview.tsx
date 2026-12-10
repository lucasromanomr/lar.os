import { Cpu, MemoryStick, Thermometer, Wifi } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import { locale, t } from "@/i18n";
import { formatBytes, formatRate, usagePercent } from "@/lib/format";
import { rxOf, txOf } from "@/shell/common/series";
import { useMetricsHistory } from "@/shell/common/useMetrics";
import { StatCard } from "./StatCard";
import styles from "./Monitor.module.css";

const peak = (values: readonly number[]) => Math.max(0, ...values);
const average = (values: readonly number[]) => (values.length ? values.reduce((a, b) => a + b, 0) / values.length : 0);
const pct = (n: number) => `${Math.round(n)}%`;

/** Four live cards: CPU, memory, temperature and network, each with its recent history. */
export function Overview({ metrics: m }: { metrics: SystemMetrics }) {
  const history = useMetricsHistory();
  const rx = rxOf(m);
  const tx = txOf(m);
  const cpu = history.map((s) => s.cpu.totalPercent);
  const mem = history.map((s) => s.memory.usedBytes);
  const temp = history.map((s) => s.temperatureCelsius ?? 0);
  const net = history.map(rxOf);
  return (
    <div className={styles.overview}>
      <StatCard icon={Cpu} tone="blue" title={t("monitor.cpu")} value={Math.round(m.cpu.totalPercent)} unit="%" history={cpu} color="var(--accent)"
        footer={t("monitor.avgPeak", { avg: pct(average(cpu)), peak: pct(peak(cpu)) })} />
      <StatCard icon={MemoryStick} tone="purple" title={t("monitor.memory")} value={formatBytes(m.memory.usedBytes, locale)}
        unit={t("monitor.ofTotal", { total: formatBytes(m.memory.totalBytes, locale) })} history={mem} color="#9a5cf0"
        footer={t("monitor.usedPercent", { n: pct(usagePercent(m.memory.usedBytes, m.memory.totalBytes)) })} />
      <StatCard icon={Thermometer} tone="red" title={t("monitor.temperature")} value={m.temperatureCelsius === null ? "—" : Math.round(m.temperatureCelsius)}
        unit="°C" history={temp} color="var(--red)"
        footer={m.temperatureCelsius === null ? t("monitor.noSensor") : t("monitor.peak", { peak: `${Math.round(peak(temp))} °C` })} />
      <StatCard icon={Wifi} tone="cyan" title={t("monitor.network")} value={formatRate(rx, locale)} unit={t("monitor.down")} history={net} color="var(--green)"
        footer={t("monitor.uploadNow", { rate: formatRate(tx, locale) })} />
    </div>
  );
}
