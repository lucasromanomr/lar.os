import { Monitor, Trash2 } from "@/design/icons";
import { useCallback, useState } from "react";
import { powerApi } from "@/api/power";
import { AppIcon, Button, IconButton, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { AddDeviceRow } from "./AddDeviceRow";
import styles from "./Energy.module.css";

/** Wake-on-LAN: saved machines with Wake and Delete, and a row to add one. */
export function WolGroup() {
  const load = useCallback(() => powerApi.devices(), []);
  const devices = useResource(load);
  const action = useAction();
  const [woken, setWoken] = useState<string | null>(null);

  const wake = (id: number, name: string) =>
    void action.run(`wake:${id}`, async () => {
      await powerApi.wake(id);
      setWoken(name);
    });

  const remove = (id: number) =>
    void action.run(`remove:${id}`, async () => {
      await powerApi.removeDevice(id);
      devices.set((list) => (list ?? []).filter((d) => d.id !== id));
    });

  const footer = action.error ?? (woken ? t("settings.energy.wol.sent", { name: woken }) : t("settings.energy.wol.hint"));
  return (
    <ListGroup anchor="settings.energy.wol" title={t("settings.energy.wol")} footer={<span className={action.error ? styles.error : undefined}>{footer}</span>}>
      {devices.data?.map((device) => (
        <ListRow key={device.id} leading={<AppIcon icon={Monitor} tone="graphite" size={30} />} title={device.name}
          subtitle={<span className={styles.mono}>{device.mac}</span>}
          trailing={<>
            <Button size="sm" disabled={action.busy !== null} onClick={() => wake(device.id, device.name)}>{t("settings.energy.wol.wake")}</Button>
            <IconButton size="sm" variant="ghost" label={t("settings.energy.wol.delete", { name: device.name })} disabled={action.busy !== null}
              onClick={() => remove(device.id)}><Trash2 aria-hidden="true" /></IconButton>
          </>} />
      ))}
      <AddDeviceRow onAdded={(device) => devices.set((list) => [...(list ?? []), device])} />
    </ListGroup>
  );
}
