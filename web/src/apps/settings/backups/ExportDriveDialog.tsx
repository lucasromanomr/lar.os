import { useState } from "react";
import { backupsApi } from "@/api/backups";
import { cloudDrivesApi } from "@/api/cloudDrives";
import { Button, Dialog, Select } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import styles from "./Backups.module.css";

type Props = { planId: number; snapshot: string; onClose: () => void };

/** List existing connections only when the owner asks to send a copy. */
export function ExportDriveDialog({ planId, snapshot, onClose }: Props) {
  const drives = useResource(cloudDrivesApi.list);
  const [selected, setSelected] = useState("");
  const [sent, setSent] = useState<string | null>(null);
  const { run, error, busy } = useAction();
  const options = drives.data?.drives
    .filter((d) => !d.readOnly && d.provider === "googleDrive" && (d.state === "connected" || d.state === "mounted"))
    .map((d) => ({ value: String(d.id), label: d.name })) ?? [];
  const drive = options.find((o) => o.value === selected) ?? options[0];
  const upload = () => {
    if (!drive || busy) return;
    void run("upload", async () => setSent(await backupsApi.uploadCopy(planId, snapshot, Number(drive.value))));
  };
  return (
    <Dialog open onOpenChange={(open) => !open && !busy && onClose()} title={t("settings.backups.export.drive")}
      description={t("settings.backups.export.hint")} actions={<>
        <Button disabled={!!busy} onClick={onClose}>{t(sent ? "common.close" : "common.cancel")}</Button>
        {!sent && <Button variant="primary" disabled={!drive || !!busy} onClick={upload}>
          {t(busy ? "settings.backups.export.sending" : "settings.backups.export.send")}
        </Button>}
      </>}>
      {sent ? <p role="status">{t("settings.backups.export.sent", { path: sent })}</p> : drive ? (
        <Select label={t("settings.backups.export.account")} options={options} value={drive.value} onChange={setSelected} disabled={!!busy} />
      ) : (
        <p className={styles.note}>{t(drives.failed ? "settings.error.generic" : drives.data ? "settings.backups.export.connect" : "common.loading")}</p>
      )}
      {error && <p role="alert" className={styles.error}>{error}</p>}
    </Dialog>
  );
}
