import { ArrowDown, ArrowUp, HardDrive, Thermometer } from "lucide-react";
import { useEffect, useState } from "react";
import { subscribeMetrics } from "../../api/client";
import type { ProcessSort, SystemMetrics } from "../../api/contracts";
import { locale, t } from "../../i18n";
import { formatBytes, formatCelsius, formatPercent, formatRate, usagePercent } from "../../lib/format";
import { useCommands } from "../../shell/context";
import { Toolbar, ToolbarSpacer } from "../../shell/Toolbar";
import { Meter } from "./Meter";
import { Processes } from "./Processes";
import { Sparkline } from "./Sparkline";

const HISTORY = 60;

type Samples = { cpu: number[]; mem: number[]; rx: number[]; tx: number[] };
const push = (list: number[], v: number) => [...list.slice(-(HISTORY - 1)), v];

function UsageRow({ label, used, total }: { label: string; used: number; total: number }) {
  const percent = usagePercent(used, total);
  return (
    <div className="usage">
      <div className="usage-head">
        <span>{label}</span>
        <span className="muted num">
          {t("monitor.usedOf", { used: formatBytes(used, locale), total: formatBytes(total, locale) })}
        </span>
      </div>
      <Meter percent={percent} label={label} />
    </div>
  );
}

export function Monitor() {
  const [metrics, setMetrics] = useState<SystemMetrics | null>(null);
  const [samples, setSamples] = useState<Samples>({ cpu: [], mem: [], rx: [], tx: [] });
  const [sort, setSort] = useState<ProcessSort>("cpu");

  useEffect(
    () =>
      subscribeMetrics((m) => {
        setMetrics(m);
        setSamples((s) => ({
          cpu: push(s.cpu, m.cpu.totalPercent),
          mem: push(s.mem, usagePercent(m.memory.usedBytes, m.memory.totalBytes)),
          rx: push(s.rx, m.network.reduce((a, n) => a + n.rxBytesPerSec, 0)),
          tx: push(s.tx, m.network.reduce((a, n) => a + n.txBytesPerSec, 0)),
        }));
      }),
    [],
  );

  useCommands("monitor", {
    run: (command) => {
      if (command === "sort.cpu") setSort("cpu");
      if (command === "sort.memory") setSort("memory");
    },
    state: (command) => ({ checked: command === `sort.${sort}` }),
  });

  const rx = samples.rx.at(-1) ?? 0;
  const tx = samples.tx.at(-1) ?? 0;

  return (
    <div className="monitor">
      <Toolbar title={t("apps.monitor")} subtitle={t("monitor.subtitle")}>
        <ToolbarSpacer />
        <div className="segmented sq" role="radiogroup" aria-label={t("monitor.sortBy")}>
          <button type="button" role="radio" className="sq" aria-checked={sort === "cpu"} onClick={() => setSort("cpu")}>
            {t("monitor.cpu")}
          </button>
          <button type="button" role="radio" className="sq" aria-checked={sort === "memory"} onClick={() => setSort("memory")}>
            {t("monitor.memory")}
          </button>
        </div>
      </Toolbar>

      <div className="monitor-scroll">
        {!metrics ? (
          <div className="empty">
            <span className="spinner" aria-label={t("common.loading")} />
          </div>
        ) : (
          <>
            <div className="monitor-grid">
              <section className="panel sq" aria-labelledby="monitor-cpu">
                <header className="panel-head">
                  <h3 id="monitor-cpu">{t("monitor.cpu")}</h3>
                  {metrics.temperatureCelsius !== null && (
                    <span className="pill" title={t("monitor.temperature")}>
                      <Thermometer aria-hidden="true" />
                      <span className="sr-only">{t("monitor.temperature")}</span>
                      {formatCelsius(metrics.temperatureCelsius, locale)}
                    </span>
                  )}
                </header>
                <p className="big-number num">{formatPercent(metrics.cpu.totalPercent, locale)}</p>
                <Sparkline values={samples.cpu} max={100} tone="cpu" label={t("monitor.cpuHistory")} />
                <ul className="cores">
                  {metrics.cpu.perCorePercent.map((p, i) => {
                    const label = t("monitor.core", { n: i + 1 });
                    return (
                      <li key={label} className="core" title={`${label}: ${formatPercent(p, locale)}`}>
                        <span className="core-bar">
                          <span style={{ height: `${Math.max(2, p)}%` }} />
                        </span>
                        <span className="core-label">{i + 1}</span>
                      </li>
                    );
                  })}
                </ul>
              </section>

              <section className="panel sq" aria-labelledby="monitor-memory">
                <header className="panel-head">
                  <h3 id="monitor-memory">{t("monitor.memory")}</h3>
                  <span className="muted small num">{formatBytes(metrics.memory.totalBytes, locale)}</span>
                </header>
                <p className="big-number num">
                  {formatPercent(usagePercent(metrics.memory.usedBytes, metrics.memory.totalBytes), locale)}
                </p>
                <Sparkline values={samples.mem} max={100} tone="mem" label={t("monitor.memoryHistory")} />
                <UsageRow label={t("monitor.ram")} used={metrics.memory.usedBytes} total={metrics.memory.totalBytes} />
                {metrics.memory.swapTotalBytes > 0 && (
                  <UsageRow label={t("monitor.swap")} used={metrics.memory.swapUsedBytes} total={metrics.memory.swapTotalBytes} />
                )}
              </section>

              <section className="panel sq" aria-labelledby="monitor-network">
                <header className="panel-head">
                  <h3 id="monitor-network">{t("monitor.network")}</h3>
                </header>
                <div className="net-now">
                  <span className="net-rate tone-rx">
                    <ArrowDown aria-label={t("monitor.download")} />
                    <span className="num">{formatRate(rx, locale)}</span>
                  </span>
                  <span className="net-rate tone-tx">
                    <ArrowUp aria-label={t("monitor.upload")} />
                    <span className="num">{formatRate(tx, locale)}</span>
                  </span>
                </div>
                <div className="net-charts">
                  <Sparkline values={samples.rx} tone="rx" label={t("monitor.download")} />
                  <Sparkline values={samples.tx} tone="tx" label={t("monitor.upload")} />
                </div>
                <ul className="net-list">
                  {metrics.network.map((n) => (
                    <li key={n.interface}>
                      <span className="net-name">{n.interface}</span>
                      <span className="muted num">↓ {formatRate(n.rxBytesPerSec, locale)}</span>
                      <span className="muted num">↑ {formatRate(n.txBytesPerSec, locale)}</span>
                    </li>
                  ))}
                </ul>
              </section>

              <section className="panel sq" aria-labelledby="monitor-disks">
                <header className="panel-head">
                  <h3 id="monitor-disks">{t("monitor.disks")}</h3>
                </header>
                {metrics.disks.length === 0 && <p className="muted">{t("monitor.none")}</p>}
                {metrics.disks.map((d) => (
                  <div key={d.mountPoint} className="disk">
                    <HardDrive aria-hidden="true" className="disk-icon" />
                    <div className="disk-body">
                      <UsageRow label={d.mountPoint} used={d.usedBytes} total={d.totalBytes} />
                      <span className="muted small">
                        {d.device} · {d.fsType}
                      </span>
                    </div>
                  </div>
                ))}
              </section>
            </div>
            <Processes sort={sort} onSort={setSort} />
          </>
        )}
      </div>
    </div>
  );
}
