import { useId } from "react";
import { Button, Dialog, Segmented, TextField } from "@/design";
import { t } from "@/i18n";
import { defaultMountName, serverProblem, splitAddress } from "../../lib/connectServer";
import { useConnectServer } from "./useConnectServer";
import styles from "./Connect.module.css";

export type ConnectServerDialogProps = { onClose: () => void; onConnected: () => void };

/** "Connect to Server…": mounts an SMB share or NFS export of another computer under Volumes. */
export function ConnectServerDialog({ onClose, onConnected }: ConnectServerDialogProps) {
  const connect = useConnectServer(() => {
    onConnected();
    onClose();
  });
  const { form, setForm, busy } = connect;
  const listId = useId();
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch });
  const problem = serverProblem(splitAddress(form));
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("files.connect.title")}
      description={t("files.connect.hint")}
      actions={
        <>
          <Button onClick={onClose}>{t("files.dialog.cancel")}</Button>
          <Button variant="primary" disabled={busy !== null || problem !== null} onClick={() => void connect.connect()}>
            {busy === "connect" ? t("files.connect.connecting") : t("files.connect.connect")}
          </Button>
        </>
      }
    >
      <div className={styles.form}>
        <Segmented label={t("files.connect.kind")} value={form.kind} onChange={(kind) => set({ kind })} options={[{ value: "smb", label: "SMB" }, { value: "nfs", label: "NFS" }]} />
        <div className={styles.row}>
          <TextField label={t("files.connect.host")} placeholder="192.168.1.20" value={form.host} autoCapitalize="none" autoComplete="off" onChange={(e) => set({ host: e.currentTarget.value })} />
          <Button disabled={busy !== null || form.host.trim() === ""} onClick={() => void connect.find()}>{t("files.connect.find")}</Button>
        </div>
        <TextField label={t(form.kind === "smb" ? "files.connect.share" : "files.connect.export")} list={listId} value={form.share} autoCapitalize="none" autoComplete="off" onChange={(e) => set({ share: e.currentTarget.value })} />
        <datalist id={listId}>{connect.found.map((share) => <option key={share} value={share} aria-label={share} />)}</datalist>
        {form.kind === "smb" && (
          <div className={styles.row}>
            <TextField label={t("files.connect.username")} placeholder={t("files.connect.guest")} value={form.username} autoCapitalize="none" autoComplete="off" onChange={(e) => set({ username: e.currentTarget.value })} />
            <TextField label={t("files.connect.password")} type="password" autoComplete="new-password" value={form.password} disabled={form.username.trim() === ""} onChange={(e) => set({ password: e.currentTarget.value })} />
          </div>
        )}
        <TextField label={t("files.connect.name")} placeholder={defaultMountName(form.share)} value={form.name} onChange={(e) => set({ name: e.currentTarget.value })} />
        {connect.found.length > 0 && <p className={styles.hint}>{t("files.connect.found", { n: connect.found.length })}</p>}
        {connect.error && <p role="alert" className={styles.error}>{t(connect.error)}</p>}
      </div>
    </Dialog>
  );
}
