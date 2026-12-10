import type { DiskMetrics } from "@/api/contracts";

/**
 * The disk people mean by "storage": the biggest one, which on a home server is the data
 * disk (on a single-disk Pi it is the root filesystem).
 */
export function mainDisk(disks: readonly DiskMetrics[]): DiskMetrics | undefined {
  let best: DiskMetrics | undefined;
  for (const disk of disks) if (!best || disk.totalBytes > best.totalBytes) best = disk;
  return best;
}
