import { useState } from "react";
import { Cpu, MemoryStick, Server, Thermometer, Wifi } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import { Segmented } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes, formatRate, usagePercent } from "@/lib/format";
import { rxOf, txOf } from "@/shell/common/series";
import { useMetricsHistory } from "@/shell/common/useMetrics";
import { average, historySeries, peak, type HistorySeries, type Span } from "./history";
import { LarCard } from "./LarCard";
import { StatCard } from "./StatCard";
import { useHistory } from "./useHistory";
import styles from "./Monitor.module.css";

const pct = (n: number) => `${Math.round(n)}%`;
const SPANS: readonly Span[] = ["live", "hour", "day", "week"];

/** Live samples drawn as the same lines a stored window gives. */
function liveSeries(history: readonly SystemMetrics[]): HistorySeries {
  return {
    cpu: history.map((s) => s.cpu.totalPercent),
    memoryBytes: history.map((s) => s.memory.usedBytes),
    temperature: history.map((s) => s.temperatureCelsius ?? 0),
    rx: history.map(rxOf),
    tx: history.map(txOf),
    larCpu: [],
    larMemory: [],
  };
}

/**
 * Live cards for CPU, memory, temperature and network plus LarOS's own use. The period switch
 * draws the last hour, day or week the server recorded instead of the last few seconds; the
 * big numbers stay live.
 */
export function Overview({ metrics: m }: { metrics: SystemMetrics }) {
  const [span, setSpan] = useState<Span>("live");
  const live = useMetricsHistory();
  // LarOS's own card always draws stored points: the hour while the others are live.
  const stored = useHistory(span === "live" ? "hour" : span);
  const kept = stored ? historySeries(stored.points, m.memory.totalBytes) : null;
  const s = span === "live" ? liveSeries(live) : kept ?? liveSeries([]);
  const windowed = span !== "live";
  const rx = rxOf(m);
  const tx = txOf(m);
  const avgPeak = (values: readonly number[], f: (n: number) => string) => t("monitor.avgPeak", { avg: f(average(values)), peak: f(peak(values)) });
  return (
    <div className={styles.overview}>
      <div className={styles.spanBar}>
        <Segmented label={t("monitor.span")} value={span} onChange={setSpan} options={SPANS.map((value) => ({ value, label: t(`monitor.span.${value}`) }))} />
        {windowed && stored?.points.length === 0 && <p className={styles.spanHint}>{t("monitor.history.empty")}</p>}
      </div>
      <StatCard icon={Cpu} tone="blue" title={t("monitor.cpu")} value={Math.round(m.cpu.totalPercent)} unit="%" history={s.cpu} color="var(--accent)"
        footer={avgPeak(s.cpu, pct)} />
      <StatCard icon={MemoryStick} tone="purple" title={t("monitor.memory")} value={formatBytes(m.memory.usedBytes, locale)}
        unit={t("monitor.ofTotal", { total: formatBytes(m.memory.totalBytes, locale) })} history={s.memoryBytes} color="var(--swatch-purple)"
        footer={windowed ? avgPeak(s.memoryBytes, (n) => formatBytes(n, locale)) : t("monitor.usedPercent", { n: pct(usagePercent(m.memory.usedBytes, m.memory.totalBytes)) })} />
      <StatCard icon={Thermometer} tone="red" title={t("monitor.temperature")} value={m.temperatureCelsius === null ? "—" : Math.round(m.temperatureCelsius)}
        unit="°C" history={s.temperature} color="var(--red)"
        footer={m.temperatureCelsius === null ? t("monitor.noSensor") : windowed ? avgPeak(s.temperature, (n) => `${Math.round(n)} °C`) : t("monitor.peak", { peak: `${Math.round(peak(s.temperature))} °C` })} />
      <StatCard icon={Wifi} tone="cyan" title={t("monitor.network")} value={formatRate(rx, locale)} unit={t("monitor.down")} history={s.rx} color="var(--green)"
        footer={windowed ? avgPeak(s.rx, (n) => formatRate(n, locale)) : t("monitor.uploadNow", { rate: formatRate(tx, locale) })} />
      <LarCard icon={Server} cpu={kept?.larCpu ?? []} memory={kept?.larMemory ?? []} />
    </div>
  );
}
