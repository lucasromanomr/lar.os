import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";

export type ArchiveDisk = { uuid: string; volume: string };
const roots = new Set(["Media", "Photos", "Videos", "Music", "Documents", "Downloads"]);
const reserved = new Set(["appdata", "apps", "volumes", "backup", "backups", "restic", "docker", "users"]);

/** Only regular subfolders, never a whole top-level collection. */
export function archiveSource(path: string, allowRoot = false): boolean {
  const parts = path.split("/");
  return roots.has(parts[0] ?? "") && (allowRoot || parts.length >= 2) && parts.length <= 16 &&
    parts.every((name) => name.length > 0 && name === name.trim() && !name.startsWith(".") &&
      !name.includes(":") && !name.includes("\\") && !reserved.has(name.toLowerCase()));
}

/** Match supported Linux filesystems on mounted USB drives with an unambiguous identity. */
export function eligibleDisks(disks: PhysicalDiskDto[]): ArchiveDisk[] {
  const eligible = disks.filter((d) => !d.system && (d.removable || d.transport === "usb")).flatMap((d) => d.partitions);
  return eligible.flatMap((p) => {
    const volume = p.mountPoint?.match(/\/Volumes\/([^/]+)$/)?.[1];
    if (!volume || !p.uuid || !/^(ext4|f2fs|xfs)$/.test(p.fsType ?? "") || !archiveSource(`Media/${volume}`)) return [];
    if (eligible.filter((other) => other.uuid === p.uuid).length !== 1) return [];
    return [{ volume, uuid: p.uuid }];
  });
}
