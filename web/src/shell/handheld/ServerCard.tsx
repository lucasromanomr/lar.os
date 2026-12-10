import { Server } from "@/design/icons";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import { AppIcon, Badge } from "@/design";
import { t } from "@/i18n";
import { formatUptimeShort } from "@/lib/uptime";
import { useServerSettings } from "../common/useServerSettings";
import styles from "./Handheld.module.css";

/** Glass card at the top of the home screen: server name, status and uptime. It takes one full row of the home grid; the gauges are widgets. */
export function ServerCard({ summary }: { summary: SystemSummaryDto | null }) {
  const settings = useServerSettings();
  return (
    <section className={`${styles.serverCard} material sq`} aria-label={t("shell.server")}>
      <div className={styles.serverInfo}>
        <div className={styles.serverName}>
          <AppIcon icon={Server} tone="dark" size={28} />
          <span className="truncate">{settings?.name ?? summary?.hostname ?? t("app.name")}</span>
        </div>
        <div className={styles.serverStatus}>
          <Badge tone={summary ? "success" : "warning"} dot>
            {summary ? t("shell.online") : t("shell.offline")}
          </Badge>
          {summary && <p className={styles.serverUptime}>{t("shell.upFor", { time: formatUptimeShort(summary.uptimeSeconds) })}</p>}
        </div>
      </div>
    </section>
  );
}
