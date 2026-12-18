import { AppWindow, Plus, Trash2 } from "@/design/icons";
import { useCallback, useState } from "react";
import type { RouteDto } from "@/api/generated/RouteDto";
import { tailscaleApi } from "@/api/remoteAccess";
import { AppIcon, Badge, Button, IconButton, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { attempt } from "./attempt";
import { ExposeDialog } from "./ExposeDialog";
import styles from "./Remote.module.css";

type Props = { dnsName: string; routes: readonly RouteDto[] };

/** Apps served on this device's `ts.net` name, each on its own HTTPS port. */
export function ExposuresGroup({ dnsName, routes }: Props) {
  const exposures = useResource(useCallback(() => tailscaleApi.exposures(), []));
  const action = useAction();
  const [adding, setAdding] = useState(false);
  const routeName = (id: number) => {
    const route = routes.find((r) => r.id === id);
    return route ? (route.appId ?? route.hostname) : `#${id}`;
  };

  const title = (
    <span className={styles.groupTitle}>
      {t("settings.remote.expose")}
      <Button size="sm" variant="plain" icon={<Plus aria-hidden="true" />} disabled={routes.length === 0}
        onClick={() => setAdding(true)}>{t("settings.remote.add")}</Button>
    </span>
  );
  const list = exposures.data ?? [];
  const footer = (
    <>
      {t(routes.length === 0 ? "settings.remote.noApps" : list.length === 0 ? "settings.remote.expose.empty" : "settings.remote.expose.footer")}
      {action.error && <span className={styles.error} role="alert"> {action.error}</span>}
    </>
  );

  return (
    <ListGroup anchor="settings.remote.expose" title={title} footer={footer}>
      {list.map((e) => {
        const url = `https://${dnsName}:${e.port}`;
        return (
          <ListRow key={e.id} leading={<AppIcon icon={AppWindow} tone="indigo" size={30} />}
            title={routeName(e.routeId)}
            subtitle={<a className={styles.link} href={url} target="_blank" rel="noreferrer noopener">{url}</a>}
            trailing={
              <span className={styles.trailing}>
                <Badge tone={e.mode === "funnel" ? "warning" : "accent"}>{t(e.mode === "funnel" ? "settings.remote.expose.funnel" : "settings.remote.expose.tailnet")}</Badge>
                {!e.active && <Badge tone="danger">{t("settings.remote.inactive")}</Badge>}
                <IconButton label={t("settings.remote.unpublishNamed", { name: routeName(e.routeId) })} size="sm" variant="ghost"
                  disabled={action.busy !== null}
                  onClick={() => void action.run(`unexpose:${e.id}`, async () => {
                    await tailscaleApi.unexpose(e.id);
                    await exposures.reload();
                  })}>
                  <Trash2 aria-hidden="true" />
                </IconButton>
              </span>
            } />
        );
      })}
      {adding && (
        <ExposeDialog routes={routes} onCancel={() => setAdding(false)} onSave={async (body) => {
          const error = await attempt(() => tailscaleApi.expose(body));
          if (!error) {
            setAdding(false);
            await exposures.reload();
          }
          return error;
        }} />
      )}
    </ListGroup>
  );
}
