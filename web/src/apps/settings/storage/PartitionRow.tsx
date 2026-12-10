import { Eject, HardDriveDownload } from "@/design/icons";
import type { PartitionDto } from "@/api/generated/PartitionDto";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import { Button, ListRow, ProgressBar } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { partitionAction, partitionPercent } from "./diskLogic";
import styles from "./Storage.module.css";

export type PartitionRowProps = {
  disk: PhysicalDiskDto;
  partition: PartitionDto;
  busy: boolean;
  onAction: (action: "mount" | "unmount") => void;
};

/** One partition: name, file system, where it is mounted, how full it is and Mount / Eject. */
export function PartitionRow({ disk, partition, busy, onAction }: PartitionRowProps) {
  const percent = partitionPercent(partition);
  const action = partitionAction(disk, partition);
  const name = partition.label ?? partition.name;
  const where = partition.mountPoint ?? t("settings.storage.notMounted");
  const usage = percent !== null && partition.totalBytes !== null && partition.usedBytes !== null
    ? t("settings.storage.usedOf", { used: formatBytes(partition.usedBytes, locale), total: formatBytes(partition.totalBytes, locale) })
    : formatBytes(partition.sizeBytes, locale);
  return (
    <ListRow
      leading={<span className={styles.partitionGlyph} aria-hidden="true" />}
      title={name}
      subtitle={
        <span className={styles.partition}>
          <span className="truncate">{[partition.fsType ?? t("settings.storage.unknownFs"), where].join(" · ")}</span>
          {percent !== null && <ProgressBar percent={percent} label={t("settings.storage.usage", { name })} />}
        </span>
      }
      trailing={
        <>
          <span>{usage}</span>
          {action && (
            <Button size="sm" disabled={busy} icon={action === "mount" ? <HardDriveDownload aria-hidden="true" /> : <Eject aria-hidden="true" />}
              onClick={() => onAction(action)}>
              {t(action === "mount" ? "settings.storage.mount" : "settings.storage.eject")}
            </Button>
          )}
        </>
      }
    />
  );
}
