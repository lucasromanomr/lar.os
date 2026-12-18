import { Network } from "@/design/icons";
import { useCallback, useState } from "react";
import type { TailscaleStatusDto } from "@/api/generated/TailscaleStatusDto";
import { tailscaleApi } from "@/api/remoteAccess";
import { AppIcon, Badge, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { type Resource, useResource } from "../useResource";
import { useAction } from "../useAction";
import { attempt } from "./attempt";
import { ConnectTailscaleDialog } from "./ConnectTailscaleDialog";
import { ForgetTailscaleKeyDialog } from "./ForgetTailscaleKeyDialog";
import styles from "./Remote.module.css";
import { tailscaleView } from "./status";
import { TailscaleKeyRow } from "./TailscaleKeyRow";
import { TurnOffTailscaleDialog } from "./TurnOffTailscaleDialog";

type Open = "connect" | "turnOff" | "forget" | null;

/**
 * Tailscale: install, start, join the tailnet, turn it off and back on with one tap (LarOS keeps the
 * options and, when asked, the auth key), and this device's name and addresses on it.
 */
export function TailscaleGroup({ status }: { status: Resource<TailscaleStatusDto> }) {
  const action = useAction();
  const kept = useResource(useCallback(() => tailscaleApi.settings(), []));
  const [open, setOpen] = useState<Open>(null);
  const data = status.data;
  const view = data ? tailscaleView(data.state, kept.data?.hasKey) : null;
  const reload = () => Promise.all([status.reload(), kept.reload()]);
  const run = (key: string, work: () => Promise<unknown>) =>
    void action.run(key, async () => {
      await work();
      await reload();
    });
  const signedIn = data?.state === "running" || data?.state === "stopped" || data?.state === "needsLogin";

  const button = (() => {
    switch (view?.action) {
      case "install": return <Button size="sm" variant="primary" onClick={() => run("install", tailscaleApi.install)}>{t("settings.remote.tailscale.install")}</Button>;
      case "startService": return <Button size="sm" variant="primary" onClick={() => run("service", tailscaleApi.startService)}>{t("settings.remote.tailscale.startService")}</Button>;
      case "connect": return <Button size="sm" variant="primary" onClick={() => setOpen("connect")}>{t("settings.remote.tailscale.connect")}</Button>;
      case "resume": return <Button size="sm" variant="primary" onClick={() => run("resume", tailscaleApi.resume)}>{t("settings.remote.tailscale.turnOn")}</Button>;
      case "turnOff": return <Button size="sm" onClick={() => setOpen("turnOff")}>{t("settings.remote.tailscale.turnOff")}</Button>;
      default: return null;
    }
  })();

  const footer = (
    <>
      {t(data?.state === "missingTun" ? "settings.remote.tailscale.missingTunHint" : "settings.remote.tailscale.footer")}
      {data?.state === "stopped" && <span> {t("settings.remote.tailscale.stoppedHint")}</span>}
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
    <ListGroup anchor="settings.remote.tailscale" title={t("settings.remote.tailscale")} footer={footer}>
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
      {signedIn && kept.data && (
        <TailscaleKeyRow kept={kept.data} running={data.state === "running"}
          onOptions={() => setOpen("connect")} onForget={() => setOpen("forget")} />
      )}
      {open === "connect" && (
        <ConnectTailscaleDialog initial={kept.data} onCancel={() => setOpen(null)} onConnect={async (body) => {
          const error = await attempt(() => tailscaleApi.up(body));
          if (!error) {
            setOpen(null);
            await reload();
          }
          return error;
        }} />
      )}
      {open === "turnOff" && (
        <TurnOffTailscaleDialog settings={kept.data} onCancel={() => setOpen(null)} onConfirm={async () => {
          const error = await attempt(tailscaleApi.down);
          if (!error) {
            setOpen(null);
            await reload();
          }
          return error;
        }} />
      )}
      {open === "forget" && (
        <ForgetTailscaleKeyDialog onCancel={() => setOpen(null)}
          onForget={() => { setOpen(null); run("forget", tailscaleApi.forgetKey); }} />
      )}
    </ListGroup>
  );
}
