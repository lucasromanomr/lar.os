import { HardDrive } from "@/design/icons";
import type { DiskMetrics } from "@/api/contracts";
import { AppIcon, EmptyState, ListGroup, ListRow, ProgressBar } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes, usagePercent } from "@/lib/format";
import styles from "./Monitor.module.css";

/** Every mounted filesystem with how full it is. */
export function Disks({ disks }: { disks: readonly DiskMetrics[] }) {
  if (disks.length === 0) return <EmptyState icon={HardDrive} title={t("monitor.none")} />;
  return (
    <section className={styles.section}>
      <ListGroup>
        {disks.map((d) => (
          <ListRow
            key={d.mountPoint}
            leading={<AppIcon icon={HardDrive} tone="orange" size={30} />}
            title={d.mountPoint}
            subtitle={
              <span className={styles.diskSub}>
                <ProgressBar percent={usagePercent(d.usedBytes, d.totalBytes)} label={d.mountPoint} />
                {`${d.device} · ${d.fsType}`}
              </span>
            }
            trailing={t("monitor.usedOf", { used: formatBytes(d.usedBytes, locale), total: formatBytes(d.totalBytes, locale) })}
          />
        ))}
      </ListGroup>
    </section>
  );
}
