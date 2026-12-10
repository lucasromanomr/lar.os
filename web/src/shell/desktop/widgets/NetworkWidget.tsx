import { ArrowDown, ArrowUp, Wifi } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import { Sparkline } from "@/design";
import { locale, t } from "@/i18n";
import { formatRate } from "@/lib/format";
import { rxOf, txOf } from "../../common/series";
import { useMetricsHistory } from "../../common/useMetrics";
import { Widget } from "./Widget";
import styles from "./Widgets.module.css";

const DOWN = "var(--accent)";
const UP = "var(--green)";

/** Current download/upload speed across all interfaces, with a short history chart. */
export function NetworkWidget({ metrics }: { metrics: SystemMetrics | null }) {
  const history = useMetricsHistory();
  const rx = metrics ? rxOf(metrics) : null;
  const tx = metrics ? txOf(metrics) : null;
  const rxHistory = history.map(rxOf);
  const txHistory = history.map(txOf);
  const down = rx === null ? "—" : formatRate(rx, locale);
  const up = tx === null ? "—" : formatRate(tx, locale);
  return (
    <Widget
      icon={Wifi}
      tone="blue"
      title={t("monitor.network")}
      size="wide"
      aside={
        <span className={styles.rates}>
          <span><ArrowDown aria-hidden="true" style={{ color: DOWN }} /> {down}</span>
          <span><ArrowUp aria-hidden="true" style={{ color: UP }} /> {up}</span>
        </span>
      }
    >
      <Sparkline
        series={[{ values: rxHistory, color: DOWN }, { values: txHistory, color: UP }]}
        label={`${t("monitor.download")} ${down}, ${t("monitor.upload")} ${up}`}
        height={56}
      />
    </Widget>
  );
}
