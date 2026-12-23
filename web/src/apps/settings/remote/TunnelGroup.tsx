import { Cloud } from "@/design/icons";
import { useState } from "react";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { AppIcon, Badge, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import type { Resource } from "../useResource";
import { useAction } from "../useAction";
import { attempt } from "./attempt";
import styles from "./Remote.module.css";
import { SecretDialog } from "./SecretDialog";
import { connectorView } from "./status";

/** Cloudflare Tunnel: the token, the connector LarOS runs, and its connections to Cloudflare. */
export function TunnelGroup({ tunnel, onSaved }: { tunnel: Resource<TunnelDto>; onSaved?: (next: TunnelDto) => void }) {
  const action = useAction();
  const [editing, setEditing] = useState(false);
  const data = tunnel.data;
  const view = data ? connectorView(data.connector) : null;

  const subtitle = !data?.configured
    ? t("settings.remote.tunnel.subtitle")
    : data.connections === null
      ? data.tunnelId
      : t("settings.remote.tunnel.connections", { count: data.connections });

  const remove = () => void action.run("remove", async () => {
    await cloudflareApi.removeTunnel();
    await tunnel.reload();
  });

  return (
    <ListGroup anchor="settings.remote.tunnel" title={t("settings.remote.tunnel")}
      footer={<>{t("settings.remote.tunnel.footer")}{action.error && <span className={styles.error} role="alert"> {action.error}</span>}</>}>
      <ListRow leading={<AppIcon icon={Cloud} tone="orange" size={30} />}
        title={t("settings.remote.tunnel.title")}
        subtitle={subtitle}
        trailing={
          <span className={styles.trailing}>
            {view && data?.configured && <Badge tone={view.tone} dot>{t(view.label)}</Badge>}
            {data?.configured && <Button size="sm" variant="plain" disabled={action.busy !== null} onClick={remove}>{t("settings.remote.turnOff")}</Button>}
            <Button size="sm" variant={data?.configured ? "secondary" : "primary"} disabled={!data} onClick={() => setEditing(true)}>
              {t(data?.configured ? "settings.remote.replace" : "settings.remote.turnOn")}
            </Button>
          </span>
        } />
      {editing && (
        <SecretDialog title={t("settings.remote.tunnel.title")} label={t("settings.remote.tunnel.token")}
          hint={t("settings.remote.tunnel.tokenHint")} onCancel={() => setEditing(false)} onSave={async (token) => {
            const error = await attempt(async () => {
              const saved = await cloudflareApi.setTunnel(token);
              tunnel.set(saved);
              if (!data?.configured) onSaved?.(saved);
            });
            if (!error) setEditing(false);
            return error;
          }} />
      )}
    </ListGroup>
  );
}
