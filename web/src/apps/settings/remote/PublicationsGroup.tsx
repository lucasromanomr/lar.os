import { Plus, RadioTower, Trash2 } from "@/design/icons";
import { useCallback, useState } from "react";
import type { RouteDto } from "@/api/generated/RouteDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { AppIcon, Button, IconButton, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { attempt } from "./attempt";
import { PublishDialog } from "./PublishDialog";
import styles from "./Remote.module.css";

type Props = { routes: readonly RouteDto[]; apiTokenConfigured: boolean; onChanged?: () => void };

/** Public names served through the tunnel; LarOS keeps their DNS records and ingress in step. */
export function PublicationsGroup({ routes, apiTokenConfigured, onChanged }: Props) {
  const publications = useResource(useCallback(() => cloudflareApi.publications(), []));
  const action = useAction();
  const [adding, setAdding] = useState(false);
  const label = (routeId: number | null) => {
    if (routeId === null) return t("settings.remote.publications.self");
    const route = routes.find((r) => r.id === routeId);
    return route ? (route.appId ?? route.hostname) : `#${routeId}`;
  };

  const title = (
    <span className={styles.groupTitle}>
      {t("settings.remote.publications")}
      <Button size="sm" variant="plain" icon={<Plus aria-hidden="true" />} disabled={!apiTokenConfigured}
        onClick={() => setAdding(true)}>{t("settings.remote.add")}</Button>
    </span>
  );
  const list = publications.data ?? [];
  const hint = !apiTokenConfigured ? "settings.remote.publications.needsToken" : list.length === 0 ? "settings.remote.publications.empty" : "settings.remote.publications.footer";

  return (
    <div id="settings.remote.publications">
    <ListGroup anchor="settings.remote.publications" title={title}
      footer={<>{t(hint)}{action.error && <span className={styles.error} role="alert"> {action.error}</span>}</>}>
      {list.map((p) => (
        <ListRow key={p.id} leading={<AppIcon icon={RadioTower} tone="orange" size={30} />}
          title={<a className={styles.link} href={p.url} target="_blank" rel="noreferrer noopener">{p.hostname}</a>}
          subtitle={label(p.routeId)}
          trailing={
            <IconButton label={t("settings.remote.unpublishNamed", { name: p.hostname })} size="sm" variant="ghost"
              disabled={action.busy !== null}
              onClick={() => void action.run(`unpublish:${p.id}`, async () => {
                await cloudflareApi.unpublish(p.id);
                await publications.reload();
                onChanged?.();
              })}>
              <Trash2 aria-hidden="true" />
            </IconButton>
          } />
      ))}
      {adding && (
        <PublishDialog routes={routes} onCancel={() => setAdding(false)} onSave={async (body) => {
          const error = await attempt(() => cloudflareApi.publish(body));
          if (!error) {
            setAdding(false);
            await publications.reload();
            onChanged?.();
          }
          return error;
        }} />
      )}
    </ListGroup>
    </div>
  );
}
