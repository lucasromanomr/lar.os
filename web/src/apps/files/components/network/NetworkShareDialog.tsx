import { useState } from "react";
import { Button, Dialog, ListGroup, ListRow, Spinner, TextField, Toggle } from "@/design";
import type { FileEntry } from "@/api/files";
import { t } from "@/i18n";
import { shareAddresses } from "../../lib/networkShare";
import { useNetworkShare, type NewShare } from "./useNetworkShare";
import styles from "./Network.module.css";

export type NetworkShareDialogProps = { entry: FileEntry; onClose: () => void };

/** "Share on Network…": shares a folder over SMB, or shows how to reach it and stops sharing. */
export function NetworkShareDialog({ entry, onClose }: NetworkShareDialogProps) {
  const network = useNetworkShare(entry.path);
  const [form, setForm] = useState<NewShare>({ name: entry.name, readOnly: false, guestAccess: false });
  const { share, status } = network;
  const missing = status && !status.installed;
  const close = <Button onClick={onClose}>{share ? t("files.share.done") : t("files.dialog.cancel")}</Button>;
  const actions = share ? (
    <>
      <Button variant="danger" disabled={network.busy} onClick={() => void network.stop(share.id)}>{t("files.network.stop")}</Button>
      {close}
    </>
  ) : (
    <>
      {close}
      <Button variant="primary" disabled={network.busy || !status || missing || form.name.trim() === ""} onClick={() => void network.create(form)}>
        {t("files.network.start")}
      </Button>
    </>
  );
  const addresses = share && shareAddresses(window.location.hostname, share.name);
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("files.network.title", { name: entry.name })} description={share ? t("files.network.sharedHint") : t("files.network.hint")} actions={actions}>
      {network.loading && <Spinner label={t("common.loading")} />}
      {(network.failed || missing) && <p role="alert" className={styles.error}>{t(missing ? "files.network.error.samba" : "files.error.generic")}</p>}
      {addresses && (
        <ListGroup>
          <ListRow title={t("files.network.addressMac")} subtitle={<span className={styles.address}>{addresses.smb}</span>} />
          <ListRow title={t("files.network.addressWindows")} subtitle={<span className={styles.address}>{addresses.windows}</span>} />
          <ListRow title={t("files.network.access")} trailing={share.guestAccess ? t("files.network.everyone") : share.users.join(", ")} />
        </ListGroup>
      )}
      {!share && status && !missing && (
        <div className={styles.form}>
          <TextField label={t("files.network.name")} value={form.name} onChange={(e) => setForm({ ...form, name: e.currentTarget.value })} />
          <ListGroup>
            <ListRow title={t("files.network.readOnly")} trailing={<Toggle label={t("files.network.readOnly")} checked={form.readOnly} onChange={(readOnly) => setForm({ ...form, readOnly })} />} />
            <ListRow title={t("files.network.guest")} subtitle={t("files.network.guestHint")} trailing={<Toggle label={t("files.network.guest")} checked={form.guestAccess} onChange={(guestAccess) => setForm({ ...form, guestAccess })} />} />
          </ListGroup>
        </div>
      )}
      {network.error && <p role="alert" className={styles.error}>{t(network.error)}</p>}
    </Dialog>
  );
}
