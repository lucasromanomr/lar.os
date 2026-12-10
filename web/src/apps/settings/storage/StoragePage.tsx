import { HardDrive } from "@/design/icons";
import { Button, EmptyState } from "@/design";
import { t } from "@/i18n";
import { disksApi } from "@/api/disks";
import { useAction } from "../useAction";
import { AlertsGroup } from "./AlertsGroup";
import { DiskGroup } from "./DiskGroup";
import { formatDateTime } from "./format";
import shared from "../Settings.module.css";
import { RemoteMountsGroup } from "./RemoteMountsGroup";
import styles from "./Storage.module.css";
import { useDisks } from "./useDisks";

/** Storage: every physical disk with its health and partitions, alerts, and network locations. */
export function StoragePage() {
  const disks = useDisks();
  const action = useAction();

  const partition = (name: string, kind: "mount" | "unmount") =>
    action.run(`part:${name}`, async () => {
      await (kind === "mount" ? disksApi.mount(name) : disksApi.unmount(name));
      await disks.reload();
    });

  return (
    <div className={shared.page}>
      {action.error && <p className={styles.banner} role="alert">{action.error}</p>}
      <AlertsGroup alerts={disks.alerts} busy={action.busy} onDismiss={(id) => void action.run(`alert:${id}`, () => disks.dismiss(id))} />
      {disks.failed && !disks.list && (
        <EmptyState icon={HardDrive} title={t("common.loadFailed")} actions={<Button onClick={() => void disks.reload()}>{t("common.retry")}</Button>} />
      )}
      {disks.list?.disks.map((disk) => (
        <DiskGroup key={disk.name} disk={disk} busy={action.busy}
          onCheck={(name) => void action.run(`check:${name}`, () => disks.checkHealth(name))}
          onPartition={(name, kind) => void partition(name, kind)} />
      ))}
      {disks.list && (
        <p className={styles.note}>
          {disks.list.checkedAt ? t("settings.storage.checkedAt", { when: formatDateTime(disks.list.checkedAt) }) : t("settings.storage.health.pending")}
        </p>
      )}
      <RemoteMountsGroup />
    </div>
  );
}
