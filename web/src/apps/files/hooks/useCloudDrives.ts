import { useEffect } from "react";
import { cloudDrivesApi, type CloudDriveList } from "@/api/cloudDrives";
import { useAsync, type Async } from "@/lib/useAsync";

// While a drive is mounting (rclone starting or restarting) the list is read again this often.
const BUSY_REFRESH_MS = 3000;

/** The cloud drives and missing packages, refreshed while any drive is changing state. */
export function useCloudDrives(): Async<CloudDriveList> {
  const drives = useAsync("cloud-drives", cloudDrivesApi.list);
  const busy = drives.data?.drives.some((drive) => drive.state === "mounting") ?? false;
  const { reload } = drives;
  useEffect(() => {
    if (!busy) return;
    const timer = setInterval(reload, BUSY_REFRESH_MS);
    return () => clearInterval(timer);
  }, [busy, reload]);
  return drives;
}
