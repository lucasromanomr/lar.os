// Pure rules of the Storage page: what a disk's state looks like and which buttons it gets.
// The server checks everything again; these only decide what to offer.

import type { HealthStatusDto } from "@/api/generated/HealthStatusDto";
import type { PartitionDto } from "@/api/generated/PartitionDto";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import type { BadgeTone } from "@/design";
import type { MessageKey } from "@/i18n";

/** File systems the server can mount. */
const MOUNTABLE = new Set(["ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "vfat", "exfat", "ntfs", "ntfs3", "hfsplus"]);

/** Badge colour of a health state. */
export function healthTone(status: HealthStatusDto): BadgeTone {
  switch (status) {
    case "healthy": return "success";
    case "warning": return "warning";
    case "failing": return "danger";
    case "unknown": return "neutral";
  }
}

/** Removable or USB disks that hold nothing of the system can be mounted and ejected from the UI. */
export function isEjectable(disk: PhysicalDiskDto): boolean {
  return !disk.system && (disk.removable || disk.transport === "usb");
}

/** What the partition's button should do, or `null` for no button. */
export function partitionAction(disk: PhysicalDiskDto, partition: PartitionDto): "mount" | "unmount" | null {
  if (!isEjectable(disk)) return null;
  if (partition.mountPoint === null) return partition.fsType !== null && MOUNTABLE.has(partition.fsType) ? "mount" : null;
  // Only mounts LarOS made (under Volumes/) can be undone from here.
  return partition.mountPoint.includes("/Volumes/") ? "unmount" : null;
}

/** Share of a mounted partition in use, 0..100; `null` while not mounted. */
export function partitionPercent(partition: PartitionDto): number | null {
  const { totalBytes, usedBytes } = partition;
  if (totalBytes === null || usedBytes === null || totalBytes <= 0) return null;
  return Math.min(100, Math.max(0, (usedBytes / totalBytes) * 100));
}

const ISSUES: Partial<Record<string, MessageKey>> = {
  smart_failed: "settings.storage.issue.smartFailed",
  attribute_failing: "settings.storage.issue.attributeFailing",
  reallocated_sectors: "settings.storage.issue.reallocatedSectors",
  pending_sectors: "settings.storage.issue.pendingSectors",
  offline_uncorrectable: "settings.storage.issue.offlineUncorrectable",
  high_temperature: "settings.storage.issue.highTemperature",
  nvme_critical_warning: "settings.storage.issue.nvmeCriticalWarning",
  low_spare: "settings.storage.issue.lowSpare",
  worn_out: "settings.storage.issue.wornOut",
  media_errors: "settings.storage.issue.mediaErrors",
  no_smart: "settings.storage.issue.noSmart",
  smart_unsupported: "settings.storage.issue.smartUnsupported",
  smart_tool_missing: "settings.storage.issue.smartToolMissing",
  smart_read_failed: "settings.storage.issue.smartReadFailed",
  no_smart_status: "settings.storage.issue.noSmartStatus",
};

/** Translation key of a health issue code; unknown codes (a newer server) get a generic text. */
export function issueKey(code: string): MessageKey {
  return ISSUES[code] ?? "settings.storage.issue.other";
}
