import { type FormEvent, useState } from "react";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";

type Props = {
  onCancel: () => void;
  /** Adds the device; answers the translated failure, or `null`. */
  onAdd: (name: string) => Promise<string | null>;
};

/** Names a new device; its QR code opens right after. */
export function AddDeviceDialog({ onCancel, onAdd }: Props) {
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return setError(t("errors.wireguardClientName"));
    setSaving(true);
    setError(await onAdd(name.trim()));
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.wireguard.add")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-wireguard-device" disabled={saving}>{t("settings.remote.wireguard.create")}</Button>
        </>
      }>
      <form id="lar-wireguard-device" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <TextField label={t("settings.remote.wireguard.deviceName")} value={name} autoFocus maxLength={32}
          placeholder={t("settings.remote.wireguard.deviceNamePlaceholder")} onChange={(e) => setName(e.currentTarget.value)} />
        {error && <p className={styles.error} role="alert">{error}</p>}
      </form>
    </Dialog>
  );
}
