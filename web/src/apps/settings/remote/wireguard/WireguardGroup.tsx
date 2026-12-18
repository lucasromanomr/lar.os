import { Info, Plus } from "@/design/icons";
import { useState } from "react";
import type { WireguardClientDto } from "@/api/generated/WireguardClientDto";
import type { WireguardStatusDto } from "@/api/generated/WireguardStatusDto";
import { wireguardApi } from "@/api/wireguard";
import { AppIcon, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useNow } from "@/shell/common/useNow";
import type { Resource } from "../../useResource";
import { useAction } from "../../useAction";
import styles from "../Remote.module.css";
import { AddDeviceDialog } from "./AddDeviceDialog";
import { tryChange } from "./describe";
import { DeviceDialog } from "./DeviceDialog";
import { DeviceRow } from "./DeviceRow";
import { initialForm } from "./device";
import { ServerDialog } from "./ServerDialog";
import { ServerRow } from "./ServerRow";

type Open = { kind: "server" } | { kind: "add" } | { kind: "device"; device: WireguardClientDto } | null;

/**
 * LarOS's own WireGuard VPN: the server, its devices with QR codes and traffic, and other
 * WireGuard servers on the machine (such as a wg-easy app), which LarOS leaves alone.
 */
export function WireguardGroup({ status }: { status: Resource<WireguardStatusDto> }) {
  const action = useAction();
  const [open, setOpen] = useState<Open>(null);
  const data = status.data;
  const server = data?.server ?? null;
  const now = useNow(30_000).getTime();
  const run = (key: string, work: () => Promise<unknown>) =>
    void action.run(key, async () => {
      await work();
      await status.reload();
    });
  const switchServer = (enabled: boolean) => data && run("server", async () => status.set(await wireguardApi.configure({ ...initialForm(data), enabled })));

  const footer = (
    <>
      {t("settings.remote.wireguard.footer")}
      {server && <span> {t("settings.remote.wireguard.router", { port: server.port })}</span>}
      {action.error && <span className={styles.error} role="alert"> {action.error}</span>}
    </>
  );

  return (
    <ListGroup anchor="settings.remote.wireguard" title={t("settings.remote.wireguard")} footer={footer}>
      <ServerRow data={data} busy={action.busy !== null} onInstall={() => run("install", wireguardApi.install)}
        onEdit={() => setOpen({ kind: "server" })} onSwitch={switchServer} />
      {data?.foreign.map((f) => (
        <ListRow key={f.name} leading={<AppIcon icon={Info} tone="yellow" size={30} />}
          title={t("settings.remote.wireguard.neighbour", { name: f.name })}
          subtitle={t(f.ports.length ? "settings.remote.wireguard.neighbourPorts" : "settings.remote.wireguard.neighbourHint", { ports: f.ports.join(", ") })} />
      ))}
      {server && data?.clients.map((device) => (
        <DeviceRow key={device.id} device={device} now={now} busy={action.busy !== null}
          onShow={() => setOpen({ kind: "device", device })}
          onSwitch={(enabled) => run(`device:${device.id}`, () => wireguardApi.setClient(device.id, enabled))} />
      ))}
      {server && (
        <ListRow title={<Button size="sm" variant="plain" icon={<Plus />} onClick={() => setOpen({ kind: "add" })}>{t("settings.remote.wireguard.add")}</Button>} />
      )}
      {open?.kind === "server" && data && (
        <ServerDialog initial={initialForm(data)} lan={data.lan} hasDevices={data.clients.length > 0}
          onCancel={() => setOpen(null)} onSave={async (body) => {
            const error = await tryChange(async () => status.set(await wireguardApi.configure(body)));
            if (!error) setOpen(null);
            return error;
          }} />
      )}
      {open?.kind === "add" && (
        <AddDeviceDialog onCancel={() => setOpen(null)} onAdd={async (name) => {
          let added: WireguardClientDto | null = null;
          const error = await tryChange(async () => (added = await wireguardApi.addClient(name)));
          if (added) {
            setOpen({ kind: "device", device: added });
            await status.reload();
          }
          return error;
        }} />
      )}
      {open?.kind === "device" && (
        <DeviceDialog device={open.device} onClose={() => setOpen(null)} onRemove={async () => {
          const error = await tryChange(() => wireguardApi.removeClient(open.device.id));
          if (!error) {
            setOpen(null);
            await status.reload();
          }
          return error;
        }} />
      )}
    </ListGroup>
  );
}
