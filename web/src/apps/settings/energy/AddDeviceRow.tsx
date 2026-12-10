import { Plus } from "@/design/icons";
import { type FormEvent, useState } from "react";
import { powerApi, type WolDevice } from "@/api/power";
import { Button, TextField } from "@/design";
import { t } from "@/i18n";
import { errorMessageKey } from "../errorMessage";
import { normalizeMac } from "./mac";
import styles from "./Energy.module.css";

/** Inline form under the device list: a name and a MAC address. */
export function AddDeviceRow({ onAdded }: { onAdded: (device: WolDevice) => void }) {
  const [name, setName] = useState("");
  const [mac, setMac] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const normalized = normalizeMac(mac);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!name.trim() || !normalized) return;
    setBusy(true);
    setError(null);
    try {
      onAdded(await powerApi.addDevice({ name: name.trim(), mac: normalized }));
      setName("");
      setMac("");
    } catch (cause) {
      setError(t(errorMessageKey(cause)));
    } finally {
      setBusy(false);
    }
  };

  return (
    <li className={styles.addRow}>
      <form className={styles.addForm} onSubmit={(e) => void submit(e)}>
        <TextField label={t("settings.energy.wol.name")} placeholder={t("settings.energy.wol.namePlaceholder")} maxLength={64} value={name}
          onChange={(e) => setName(e.target.value)} />
        <TextField label={t("settings.energy.wol.mac")} placeholder="AA:BB:CC:DD:EE:FF" value={mac} autoCapitalize="characters" spellCheck={false}
          error={mac && !normalized ? t("settings.energy.wol.macError") : undefined} onChange={(e) => setMac(e.target.value)} />
        <Button type="submit" size="sm" icon={<Plus aria-hidden="true" />} disabled={busy || !name.trim() || !normalized}>{t("settings.energy.wol.add")}</Button>
      </form>
      {error && <p className={styles.error} role="alert">{error}</p>}
    </li>
  );
}
