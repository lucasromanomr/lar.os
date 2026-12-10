import { HardDrive } from "@/design/icons";
import { ProgressBar, cx } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes, usagePercent } from "@/lib/format";
import { useDiskUsage } from "../hooks/useDiskUsage";
import styles from "./FilesSidebar.module.css";

/** Sidebar footer: how full the storage disk is. Renders nothing until metrics arrive. */
export function DiskUsage() {
  const disk = useDiskUsage();
  if (!disk || disk.totalBytes === 0) return null;
  const free = formatBytes(disk.totalBytes - disk.usedBytes, locale);
  const total = formatBytes(disk.totalBytes, locale);
  return (
    <div className={cx(styles.disk, "sq")}>
      <div className={styles.diskHead}>
        <HardDrive aria-hidden="true" />
        <span>{t("files.disk.label")}</span>
      </div>
      <ProgressBar label={t("files.disk.label")} percent={usagePercent(disk.usedBytes, disk.totalBytes)} />
      <p className={styles.diskText}>{t("files.disk.free", { free, total })}</p>
    </div>
  );
}
