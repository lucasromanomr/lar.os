import { Network } from "@/design/icons";
import { useState } from "react";
import type { TailscaleStatusDto } from "@/api/generated/TailscaleStatusDto";
import { tailscaleApi } from "@/api/remoteAccess";
import { AppIcon, Badge, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import type { Resource } from "../useResource";
import { useAction } from "../useAction";
import { attempt } from "./attempt";
import { ConnectTailscaleDialog } from "./ConnectTailscaleDialog";
import styles from "./Remote.module.css";
import { tailscaleView } from "./status";

/** Tailscale: install, start, join the tailnet, and this device's name and addresses on it. */
export function TailscaleGroup({ status }: { status: Resource<TailscaleStatusDto> }) {
  const action = useAction();
  const [connecting, setConnecting] = useState(false);
  const data = status.data;
  const view = data ? tailscaleView(data.state) : null;
  const run = (key: string, work: () => Promise<unknown>) =>
    void action.run(key, async () => {
      await work();
      await status.reload();
    });

  const button = (() => {
    switch (view?.action) {
      case "install": return <Button size="sm" variant="primary" onClick={() => run("install", tailscaleApi.install)}>{t("settings.remote.tailscale.install")}</Button>;
      case "startService": return <Button size="sm" variant="primary" onClick={() => run("service", tailscaleApi.startService)}>{t("settings.remote.tailscale.startService")}</Button>;
      case "connect": return <Button size="sm" variant="primary" onClick={() => setConnecting(true)}>{t("settings.remote.tailscale.connect")}</Button>;
      case "disconnect": return <Button size="sm" onClick={() => run("down", tailscaleApi.down)}>{t("settings.remote.tailscale.disconnect")}</Button>;
      default: return null;
    }
  })();

  const footer = (
    <>
      {t(data?.state === "missingTun" ? "settings.remote.tailscale.missingTunHint" : "settings.remote.tailscale.footer")}
      {data?.authUrl && (
        <span className={styles.links}>
          <a className={styles.link} href={data.authUrl} target="_blank" rel="noreferrer noopener">{t("settings.remote.tailscale.openLogin")}</a>
        </span>
      )}
      {data?.state === "running" && !data.httpsEnabled && <span> {t("settings.remote.tailscale.httpsOff")}</span>}
      {action.error && <span className={styles.error} role="alert"> {action.error}</span>}
    </>
  );

  return (
    <ListGroup title={t("settings.remote.tailscale")} footer={footer}>
      <ListRow leading={<AppIcon icon={Network} tone="indigo" size={30} />}
        title={t("settings.remote.tailscale.title")}
        subtitle={data?.dnsName ?? (data?.tailnet ? data.tailnet : t("settings.remote.tailscale.subtitle"))}
        trailing={
          <span className={styles.trailing}>
            {view && <Badge tone={view.tone} dot>{t(view.label)}</Badge>}
            {action.busy === null && button}
          </span>
        } />
      {data?.state === "running" && (
        <ListRow title={t("settings.remote.tailscale.addresses")}
          subtitle={<span className={styles.mono}>{data.ips.join(", ")}</span>}
          trailing={<span className={styles.trailing}>
            {t("settings.remote.tailscale.peers", { count: data.peers.filter((p) => p.online).length, total: data.peers.length })}
            <Button size="sm" variant="plain" onClick={() => run("logout", tailscaleApi.logout)}>{t("settings.remote.tailscale.logout")}</Button>
          </span>} />
      )}
      {connecting && (
        <ConnectTailscaleDialog onCancel={() => setConnecting(false)} onConnect={async (body) => {
          const error = await attempt(() => tailscaleApi.up(body));
          if (!error) {
            setConnecting(false);
            await status.reload();
          }
          return error;
        }} />
      )}
    </ListGroup>
  );
}
