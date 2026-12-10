import { HardDrive } from "@/design/icons";
import type { SystemMetrics } from "@/api/contracts";
import { Ring } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes, usagePercent } from "@/lib/format";
import { mainDisk } from "../../common/mainDisk";
import { Widget } from "./Widget";
import styles from "./Widgets.module.css";

/** Ring with how full the data disk is, and the free space under it. */
export function StorageWidget({ metrics }: { metrics: SystemMetrics | null }) {
  const disk = metrics ? mainDisk(metrics.disks) : undefined;
  const percent = disk ? usagePercent(disk.usedBytes, disk.totalBytes) : 0;
  return (
    <Widget icon={HardDrive} tone="orange" title={t("widgets.storage")}>
      <div className={styles.storage}>
        <Ring percent={percent} label={t("widgets.storage")} size={68} thickness={8} />
        <p className={styles.bigNumber}>
          {Math.round(percent)}
          <small>%</small>
        </p>
      </div>
      <p className={styles.footnote}>
        {disk ? t("widgets.free", { size: formatBytes(disk.totalBytes - disk.usedBytes, locale) }) : "—"}
      </p>
    </Widget>
  );
}
