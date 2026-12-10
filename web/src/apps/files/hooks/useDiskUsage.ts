import { useEffect, useState } from "react";
import { api } from "@/api/client";
import type { DiskMetrics } from "@/api/contracts";

/**
 * The disk shown under the sidebar.
 * shortcut: the client does not know which disk holds the files root, so it shows the biggest
 * one; add the files root's mount point to the files API if that ever misleads.
 */
export function useDiskUsage(): DiskMetrics | undefined {
  const [disk, setDisk] = useState<DiskMetrics>();
  useEffect(() => {
    let live = true;
    api.metrics().then(
      (m) => live && setDisk([...m.disks].sort((a, b) => b.totalBytes - a.totalBytes)[0]),
      () => {},
    );
    return () => {
      live = false;
    };
  }, []);
  return disk;
}
