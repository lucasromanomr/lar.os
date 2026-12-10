import { useCallback } from "react";
import { disksApi } from "@/api/disks";
import type { DiskAlertDto } from "@/api/generated/DiskAlertDto";
import type { DiskHealthDto } from "@/api/generated/DiskHealthDto";
import type { DiskListDto } from "@/api/generated/DiskListDto";
import { useResource } from "../useResource";

type Snapshot = { list: DiskListDto; alerts: DiskAlertDto[] };

/** Disks, alerts and the calls that change them. */
export type DisksData = {
  list: DiskListDto | null;
  alerts: DiskAlertDto[];
  failed: boolean;
  reload: () => Promise<void>;
  /** Fresh SMART read of one disk, shown in place of the monitor's last result. */
  checkHealth: (disk: string) => Promise<DiskHealthDto>;
  dismiss: (id: number) => Promise<void>;
};

/** Loads the disk list and alerts together; actions update what they change. */
export function useDisks(): DisksData {
  const load = useCallback(() => Promise.all([disksApi.list(), disksApi.alerts()]).then(([list, alerts]): Snapshot => ({ list, alerts })), []);
  const { data, failed, reload, set } = useResource(load);

  const checkHealth = useCallback(async (disk: string) => {
    const health = await disksApi.health(disk);
    set((s) => s && { ...s, list: { ...s.list, disks: s.list.disks.map((d) => (d.name === disk ? { ...d, health } : d)) } });
    return health;
  }, [set]);

  const dismiss = useCallback(async (id: number) => {
    await disksApi.dismissAlert(id);
    set((s) => s && { ...s, alerts: s.alerts.map((a) => (a.id === id ? { ...a, dismissed: true } : a)) });
  }, [set]);

  return { list: data?.list ?? null, alerts: data?.alerts ?? [], failed, reload, checkHealth, dismiss };
}
