import { ArrowDown, ArrowUp, Thermometer } from "lucide-react";
import { useEffect, useState } from "react";
import { subscribeMetrics } from "../../api/client";
import type { SystemMetrics } from "../../api/contracts";
import { locale, t } from "../../i18n";
import { formatBytes, formatCelsius, formatPercent, formatRate, usagePercent } from "../../lib/format";
import { Meter } from "./Meter";
import { Processes } from "./Processes";

function UsageRow({ label, used, total }: { label: string; used: number; total: number }) {
  const percent = usagePercent(used, total);
  return (
    <div className="usage">
      <div className="usage-head">
        <span>{label}</span>
        <span className="muted">
          {t("monitor.usedOf", { used: formatBytes(used, locale), total: formatBytes(total, locale) })}
        </span>
      </div>
      <Meter percent={percent} label={label} />
    </div>
  );
}

export function Monitor() {
  const [metrics, setMetrics] = useState<SystemMetrics | null>(null);

  useEffect(() => subscribeMetrics(setMetrics), []);

  return (
    <div className="monitor">
      {!metrics ? (
        <p className="muted pad">{t("common.loading")}</p>
      ) : (
        <div className="monitor-grid">
          <section className="card" aria-labelledby="monitor-cpu">
            <header className="card-head">
              <h3 id="monitor-cpu">{t("monitor.cpu")}</h3>
              {metrics.temperatureCelsius !== null && (
                <span className="pill" title={t("monitor.temperature")}>
                  <Thermometer aria-hidden="true" />
                  <span className="sr-only">{t("monitor.temperature")}</span>
                  {formatCelsius(metrics.temperatureCelsius, locale)}
                </span>
              )}
            </header>
            <p className="big-number">{formatPercent(metrics.cpu.totalPercent, locale)}</p>
            <ul className="cores">
              {metrics.cpu.perCorePercent.map((p, i) => {
                const label = t("monitor.core", { n: i + 1 });
                return (
                  <li key={label} className="core">
                    <span className="core-label">{label}</span>
                    <Meter percent={p} label={label} />
                    <span className="core-value num">{formatPercent(p, locale)}</span>
                  </li>
                );
              })}
            </ul>
          </section>

          <div className="monitor-stack">
            <section className="card" aria-labelledby="monitor-memory">
              <header className="card-head">
                <h3 id="monitor-memory">{t("monitor.memory")}</h3>
              </header>
              <p className="big-number">
                {formatPercent(usagePercent(metrics.memory.usedBytes, metrics.memory.totalBytes), locale)}
              </p>
              <UsageRow label={t("monitor.ram")} used={metrics.memory.usedBytes} total={metrics.memory.totalBytes} />
              {metrics.memory.swapTotalBytes > 0 && (
                <UsageRow
                  label={t("monitor.swap")}
                  used={metrics.memory.swapUsedBytes}
                  total={metrics.memory.swapTotalBytes}
                />
              )}
            </section>

            <section className="card" aria-labelledby="monitor-network">
              <header className="card-head">
                <h3 id="monitor-network">{t("monitor.network")}</h3>
              </header>
              {metrics.network.length === 0 && <p className="muted">{t("monitor.none")}</p>}
              <ul className="net-list">
                {metrics.network.map((n) => (
                  <li key={n.interface}>
                    <span className="net-name">{n.interface}</span>
                    <span className="net-rate" title={t("monitor.download")}>
                      <ArrowDown aria-label={t("monitor.download")} />
                      {formatRate(n.rxBytesPerSec, locale)}
                    </span>
                    <span className="net-rate" title={t("monitor.upload")}>
                      <ArrowUp aria-label={t("monitor.upload")} />
                      {formatRate(n.txBytesPerSec, locale)}
                    </span>
                  </li>
                ))}
              </ul>
            </section>

          </div>

          <section className="card" aria-labelledby="monitor-disks">
            <header className="card-head">
              <h3 id="monitor-disks">{t("monitor.disks")}</h3>
            </header>
            {metrics.disks.length === 0 && <p className="muted">{t("monitor.none")}</p>}
            {metrics.disks.map((d) => (
              <div key={d.mountPoint} className="disk">
                <UsageRow label={d.mountPoint} used={d.usedBytes} total={d.totalBytes} />
                <span className="muted small">
                  {d.device} · {d.fsType}
                </span>
              </div>
            ))}
          </section>

          <Processes />
        </div>
      )}
    </div>
  );
}
