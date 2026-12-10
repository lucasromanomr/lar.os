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

function Rate({ icon: Icon, color, label, value }: { icon: typeof ArrowDown; color: string; label: string; value: string }) {
  return (
    <div className={styles.rate}>
      <span className={styles.rateLabel}>
        <Icon aria-hidden="true" style={{ color }} /> {label}
      </span>
      <span className={styles.value}>{value}</span>
    </div>
  );
}

type Props = {
  metrics: SystemMetrics | null;
  /** Parts to draw; all by default (the home screen lets people pick). */
  show?: ReadonlyArray<"download" | "upload" | "chart">;
};

/** Download and upload speed across all interfaces, next to a short live chart of both. */
export function NetworkWidget({ metrics, show = ["download", "upload", "chart"] }: Props) {
  const history = useMetricsHistory();
  const rx = metrics ? rxOf(metrics) : null;
  const tx = metrics ? txOf(metrics) : null;
  const down = rx === null ? "—" : formatRate(rx, locale);
  const up = tx === null ? "—" : formatRate(tx, locale);
  return (
    <Widget icon={Wifi} tone="blue" title={t("monitor.network")}>
      <div className={styles.network}>
        <div className={styles.rates}>
          {show.includes("download") && <Rate icon={ArrowDown} color={DOWN} label={t("monitor.download")} value={down} />}
          {show.includes("upload") && <Rate icon={ArrowUp} color={UP} label={t("monitor.upload")} value={up} />}
        </div>
        {show.includes("chart") && (
        <Sparkline
          className={styles.netChart}
          series={[
            ...(show.includes("download") ? [{ values: history.map(rxOf), color: DOWN }] : []),
            ...(show.includes("upload") ? [{ values: history.map(txOf), color: UP }] : []),
          ]}
          label={`${t("monitor.download")} ${down}, ${t("monitor.upload")} ${up}`}
          height={92}
        />
        )}
      </div>
    </Widget>
  );
}
