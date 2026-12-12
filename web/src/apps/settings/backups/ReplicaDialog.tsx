import { useState } from "react";
import { backupsApi } from "@/api/backups";
import { cloudDrivesApi } from "@/api/cloudDrives";
import type { BackupReplicaDto } from "@/api/generated/BackupReplicaDto";
import { Button, Dialog, Select, TextField } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { writableDrives } from "./writableDrives";
import styles from "./Backups.module.css";

type Props = { planId: number; info: BackupReplicaDto | null; onClose: () => void; reload: () => Promise<void> };

/** Keep destination changes explicit so a pending queue never silently changes accounts. */
export function ReplicaDialog({ planId, info, onClose, reload }: Props) {
  const drives = useResource(cloudDrivesApi.list);
  const [selected, setSelected] = useState("");
  const [count, setCount] = useState(String(info?.keepLast ?? 3));
  const [removing, setRemoving] = useState(false);
  const { run, busy, error, clearError } = useAction();
  const options = writableDrives(drives.data);
  const drive = info ? options.find((o) => Number(o.value) === info.driveId)
    : options.find((o) => o.value === selected) ?? options[0];
  const valid = /^\d{1,3}$/.test(count) && Number(count) > 0 && Number(count) <= 100;
  const submit = async () => {
    if (busy || (!removing && (!drive || !valid))) return;
    const saved = await run("save", () => removing
      ? backupsApi.disableReplica(planId)
      : backupsApi.enableReplica(planId, { driveId: Number(drive?.value), keepLast: Number(count) }));
    if (saved) {
      await reload();
      onClose();
    }
  };
  return (
    <Dialog open onOpenChange={(open) => !open && !busy && onClose()} title={t("settings.backups.replica.title")}
      description={removing ? t("settings.backups.replica.stopHint", { folder: info?.folder ?? "" })
        : t("settings.backups.replica.hint")}
      actions={<>
        <Button disabled={!!busy} onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant={removing ? "danger" : "primary"} disabled={!!busy || (!removing && (!drive || !valid))} onClick={() => void submit()}>
          {t(removing ? "settings.backups.replica.stop" : "common.save")}
        </Button>
      </>}>
      {!removing && <div className={styles.form}>
        {drive ? <>
          <Select label={t("settings.backups.export.account")} options={options}
            value={drive.value} onChange={setSelected} disabled={!!busy || !!info} />
          <TextField label={t("settings.backups.replica.retention")} inputMode="numeric" disabled={!!busy}
            value={count} onChange={(e) => setCount(e.currentTarget.value)} />
          {!valid && <p className={styles.error} role="alert">{t("errors.backupReplicaRetention")}</p>}
          <p className={styles.note}>{t("settings.backups.replica.retentionHint")}</p>
        </> : <p className={styles.note}>{t(drives.failed ? "settings.error.generic"
          : drives.data ? "settings.backups.export.connect" : "common.loading")}</p>}
        {info && <Button variant="danger" disabled={!!busy} onClick={() => { clearError(); setRemoving(true); }}>
          {t("settings.backups.replica.stop")}
        </Button>}
      </div>}
      {error && <p role="alert" className={styles.error}>{error}</p>}
    </Dialog>
  );
}
