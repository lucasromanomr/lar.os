import { useContext, useState } from "react";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { AppIcon, Badge, Button, Card, ListGroup, ListRow, Spinner } from "@/design";
import { Cloud } from "@/design/icons";
import { t } from "@/i18n";
import type { Resource } from "../useResource";
import { CloudflareAdvanced } from "./cloudflare/CloudflareAdvanced";
import { ConnectCloudflareDialog } from "./cloudflare/ConnectCloudflareDialog";
import { CloudflareReturnContext } from "./cloudflare/connectionResult";
import { DisconnectCloudflareDialog } from "./cloudflare/DisconnectCloudflareDialog";
import styles from "./Remote.module.css";
import { connectorView } from "./status";

type Props = {
  tunnel: Resource<TunnelDto>;
  onSaved: (next: TunnelDto) => void;
  onKeySaved: () => void;
};

const disconnected = (tunnel: TunnelDto): TunnelDto => ({
  ...tunnel, configured: false, tunnelId: null, tunnelName: null, accountName: null,
  connector: "absent", connections: null, createdByLaros: false,
});

/** Shows the Cloudflare connection and keeps the guided and manual actions in one place. */
export function TunnelGroup({ tunnel, onSaved, onKeySaved }: Props) {
  const [connecting, setConnecting] = useState(false);
  const [disconnecting, setDisconnecting] = useState<TunnelDto | null>(null);
  const [advanced, setAdvanced] = useState(false);
  const { result, dismiss, expire } = useContext(CloudflareReturnContext);
  const data = tunnel.data;
  const view = data?.configured ? connectorView(data.connector) : null;
  const closeConnect = () => { setConnecting(false); dismiss(); };
  const initial = result?.kind !== "connected" ? result : null;

  return <ListGroup anchor="settings.remote.tunnel" title={t("settings.remote.tunnel")} footer={t("settings.remote.tunnel.footer")}>
    <ListRow leading={<AppIcon icon={Cloud} tone="orange" size={30} />} title={t("settings.remote.tunnel.title")}
      subtitle={data?.configured ? (data.connections === null ? data.tunnelId
        : t("settings.remote.tunnel.connections", { count: data.connections })) : t("settings.remote.tunnel.subtitle")}
      trailing={<span className={styles.trailing}>
        {view && <Badge tone={view.tone} dot>{t(view.label)}</Badge>}
        {!data && (tunnel.failed
          ? <Button size="sm" onClick={() => void tunnel.reload()}>{t("common.retry")}</Button>
          : <Spinner label={t("common.loading")} />)}
        {data && !data.configured && <Button variant="primary" size="sm" onClick={() => setConnecting(true)}>
          {t("cloudflareConnect.title")}
        </Button>}
        {data?.configured && <Button size="sm" variant="plain" onClick={() => setDisconnecting(data)}>
          {t("cloudflareConnect.disconnect")}
        </Button>}
      </span>} />
    {data && <ConnectionDetails tunnel={data} open={() => setConnecting(true)} forget={() => setDisconnecting(data)} />}
    {data && <ListRow title={t("cloudflareConnect.advanced")} trailing={
      <Button size="sm" aria-expanded={advanced} onClick={() => setAdvanced(!advanced)}>
        {t(advanced ? "cloudflareConnect.hideAdvanced" : "cloudflareConnect.showAdvanced")}
      </Button>
    } />}
    {advanced && data && <CloudflareAdvanced tunnel={data} onKeySaved={onKeySaved} onSaved={(next) => {
      if (data.configured) tunnel.set(next);
      else onSaved(next);
    }} />}
    {data && (connecting || initial) && <ConnectCloudflareDialog initial={initial} tunnel={data}
      onClose={closeConnect} onExpired={expire} onDone={(next) => {
        closeConnect();
        onSaved(next);
      }} />}
    {disconnecting && <DisconnectCloudflareDialog tunnel={disconnecting} onClose={() => setDisconnecting(null)}
      onRemoved={() => tunnel.set((current) => current ? disconnected(current) : current)}
      onChanged={() => void tunnel.reload()} />}
  </ListGroup>;
}

function ConnectionDetails({ tunnel, open, forget }: { tunnel: TunnelDto; open: () => void; forget: () => void }) {
  const { configured, credential, accountName, tunnelName, reconnectNeeded, oauthAvailable } = tunnel;
  return <>
    {credential !== "none" && <ListRow title={t("cloudflareConnect.credential")}
      subtitle={t(credential === "oauth" ? "cloudflareConnect.accountCredential" : "cloudflareConnect.keyCredential")}
      trailing={!configured && credential === "oauth" && <Button size="sm" onClick={forget}>{t("cloudflareConnect.forgetSignIn")}</Button>} />}
    {configured && accountName !== null && <ListRow title={t("cloudflareConnect.account")} subtitle={<bdi>{accountName}</bdi>} />}
    {configured && tunnelName !== null && <ListRow title={t("cloudflareConnect.tunnelName")} subtitle={<bdi>{tunnelName}</bdi>} />}
    {reconnectNeeded && <Card as="li" variant="inset" padding="sm">
      <div className={styles.form}>
        <div>
          <strong>{t(oauthAvailable ? "cloudflareConnect.reconnectTitle" : "cloudflareConnect.useKey")}</strong>
          <p className={styles.note}>{t("cloudflareConnect.reconnectHint")}</p>
        </div>
        <div><Button variant="primary" size="sm" onClick={open}>
          {t(oauthAvailable ? "cloudflareConnect.signInAgain" : "cloudflareConnect.useKey")}
        </Button></div>
      </div>
    </Card>}
    {configured && credential === "none" && <ListRow title={t("cloudflareConnect.credential")}
      trailing={<Button variant="primary" size="sm" onClick={open}>{t("cloudflareConnect.title")}</Button>} />}
  </>;
}
