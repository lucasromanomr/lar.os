import { Clock, Cpu, MemoryStick, Server, Tag } from "@/design/icons";
import { AppIcon, Badge, Card, ListGroup, ListRow } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { formatUptime } from "@/lib/uptime";
import { useServerSettings } from "@/shell/common/useServerSettings";
import { useSummary } from "@/shell/common/useSummary";
import { ServerNameRow } from "./general/ServerNameRow";
import { TimeZoneRow } from "./general/TimeZoneRow";
import { SoftwareUpdateGroup } from "./general/SoftwareUpdateGroup";
import { LanguageGroup } from "./LanguageGroup";
import styles from "./Settings.module.css";

/** Server name, version, uptime and hardware at a glance; name, time zone and update channel. */
export function GeneralPage() {
  const summary = useSummary();
  const settings = useServerSettings();
  return (
    <div className={styles.page}>
      <Card padding="lg" className={styles.hero}>
        <AppIcon icon={Server} tone="dark" size={72} />
        <div>
          <p className={styles.heroName}>{settings?.name ?? summary?.hostname ?? "…"}</p>
          <p className={styles.heroLine}>{summary ? `${summary.hostname}.local` : ""}</p>
          <div className={styles.badges}>
            <Badge tone="success" dot>{t("settings.version", { version: __APP_VERSION__ })}</Badge>
            {summary && <Badge tone="accent" dot>{t("shell.upFor", { time: formatUptime(summary.uptimeSeconds) })}</Badge>}
          </div>
        </div>
      </Card>
      <ListGroup anchor="settings.thisServer" title={t("settings.thisServer")}>
        <ServerNameRow name={settings?.name} />
        <ListRow leading={<AppIcon icon={Server} tone="blue" size={30} />} title={t("settings.hostname")} trailing={summary?.hostname ?? "…"} />
        <ListRow leading={<AppIcon icon={Tag} tone="green" size={30} />} title={t("about.version")} trailing={__APP_VERSION__} />
        <ListRow leading={<AppIcon icon={Clock} tone="pink" size={30} />} title={t("about.uptime")} trailing={summary ? formatUptime(summary.uptimeSeconds) : "…"} />
      </ListGroup>
      <ListGroup anchor="settings.general.timezone">
        <TimeZoneRow timezone={settings?.timezone} locked={summary?.trial} />
      </ListGroup>
      <LanguageGroup />
      <SoftwareUpdateGroup settings={settings} />
      <ListGroup anchor="settings.hardware" title={t("settings.hardware")}>
        <ListRow leading={<AppIcon icon={MemoryStick} tone="purple" size={30} />} title={t("monitor.memory")}
          subtitle={summary ? t("settings.inUse", { size: formatBytes(summary.memoryUsedBytes, locale) }) : undefined}
          trailing={summary ? formatBytes(summary.memoryTotalBytes, locale) : "…"} />
        <ListRow leading={<AppIcon icon={Cpu} tone="indigo" size={30} />} title={t("settings.load")}
          trailing={summary ? summary.load.map((l) => l.toFixed(2)).join(" · ") : "…"} />
      </ListGroup>
    </div>
  );
}
