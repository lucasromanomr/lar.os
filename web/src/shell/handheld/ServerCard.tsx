import { Server } from "@/design/icons";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { AppIcon, Badge, Ring } from "@/design";
import { t } from "@/i18n";
import { usagePercent } from "@/lib/format";
import { formatUptimeShort } from "@/lib/uptime";
import { useMetrics } from "../common/useMetrics";
import { useServerSettings } from "../common/useServerSettings";
import { mainDisk } from "../common/mainDisk";
import styles from "./Handheld.module.css";

function Gauge({ label, percent }: { label: string; percent: number | null }) {
  return (
    <div className={styles.gauge}>
      <Ring percent={percent ?? 0} label={label} size={54} thickness={6}>
        <span className={styles.gaugeValue}>{percent === null ? "—" : `${Math.round(percent)}%`}</span>
      </Ring>
      <span className={styles.gaugeLabel}>{label}</span>
    </div>
  );
}

/** Glass card at the top of the home screen: server name, status, uptime and three gauges. */
export function ServerCard({ summary }: { summary: SystemSummaryDto | null }) {
  const metrics = useMetrics();
  const settings = useServerSettings();
  const disk = metrics ? mainDisk(metrics.disks) : undefined;
  return (
    <section className={`${styles.serverCard} material sq`} aria-label={t("shell.server")}>
      <div className={styles.serverInfo}>
        <div className={styles.serverName}>
          <AppIcon icon={Server} tone="dark" size={28} />
          <span className="truncate">{settings?.name ?? summary?.hostname ?? t("app.name")}</span>
        </div>
        <Badge tone={summary ? "success" : "warning"} dot>
          {summary ? t("shell.online") : t("shell.offline")}
        </Badge>
        {summary && <p className={styles.serverUptime}>{t("shell.upFor", { time: formatUptimeShort(summary.uptimeSeconds) })}</p>}
      </div>
      <div className={styles.gauges}>
        <Gauge label={t("monitor.cpu")} percent={metrics?.cpu.totalPercent ?? null} />
        <Gauge label={t("shell.mem")} percent={metrics ? usagePercent(metrics.memory.usedBytes, metrics.memory.totalBytes) : null} />
        <Gauge label={t("shell.disk")} percent={disk ? usagePercent(disk.usedBytes, disk.totalBytes) : null} />
      </div>
    </section>
  );
}
