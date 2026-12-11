import { Globe } from "@/design/icons";
import type { TailscalePeerDto } from "@/api/generated/TailscalePeerDto";
import { tailscaleApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import type { WidgetSize } from "../../../handheld/home/widgetModel";
import { Widget } from "../Widget";
import { usePolled } from "./usePolled";
import styles from "./Server.module.css";

const ROWS: Record<WidgetSize, number> = { small: 0, wide: 3, large: 9 };

function Peer({ peer }: { peer: TailscalePeerDto }) {
  return (
    <li className={styles.row}>
      <span className={styles.dot} data-mood={peer.online ? "ok" : "off"} />
      <span className={styles.rowName}>{peer.name}</span>
      <span className={styles.rowValue}>{peer.os}</span>
    </li>
  );
}

/** Tailscale at a glance: connected or not, the server's tailnet name and which devices are online. */
export function RemoteWidget({ size }: { size: WidgetSize }) {
  const { data } = usePolled("tailscale", tailscaleApi.status, 60_000);
  const online = data?.peers.filter((peer) => peer.online).length ?? 0;
  // Online devices first: they are the ones people look for.
  const peers = [...(data?.peers ?? [])].sort((a, b) => Number(b.online) - Number(a.online)).slice(0, ROWS[size]);
  return (
    <Widget icon={Globe} tone="blue" title={t("widgets.remote")}>
      {data ? (
        <>
          <div className={styles.stack}>
            <p className={`${styles.headline} ${styles.status}`}>
              <span className={styles.dot} data-mood={data.state === "running" ? "ok" : data.state === "starting" ? "busy" : "off"} />
              {t(`settings.remote.tailscale.${data.state}`)}
            </p>
            {data.dnsName && <p className={styles.footnote}>{data.dnsName}</p>}
          </div>
          {peers.length > 0 && <ul className={styles.rows}>{peers.map((peer) => <Peer key={peer.dnsName || peer.name} peer={peer} />)}</ul>}
          {data.state === "running" && (
            <p className={`${styles.footnote} ${styles.bottom}`}>{t("settings.remote.tailscale.peers", { count: online, total: data.peers.length })}</p>
          )}
        </>
      ) : (
        <p className={styles.big}>—</p>
      )}
    </Widget>
  );
}
