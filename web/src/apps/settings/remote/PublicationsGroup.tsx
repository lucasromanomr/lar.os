import { useState } from "react";
import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { RouteDto } from "@/api/generated/RouteDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { AppIcon, Button, IconButton, ListGroup, ListRow } from "@/design";
import { Plus, RadioTower, Trash2 } from "@/design/icons";
import { t } from "@/i18n";
import { useResource } from "../useResource";
import { attempt } from "./attempt";
import { publicationTarget } from "./publicationTarget";
import { PublishDialog } from "./PublishDialog";
import styles from "./Remote.module.css";
import { UnpublishDialog } from "./UnpublishDialog";

type Props = { routes: readonly RouteDto[] | null; tunnel: TunnelDto | null; onChanged?: () => void };

/** Lists public names, including those needing cleanup after an uninstall or tunnel deletion. */
export function PublicationsGroup({ routes, tunnel, onChanged }: Props) {
  const publications = useResource(cloudflareApi.publications);
  const [adding, setAdding] = useState(false);
  const [removing, setRemoving] = useState<PublicationDto | null>(null);
  const list = publications.data ?? [];
  if (!tunnel?.configured && list.length === 0) return null;
  const canPublish = tunnel?.configured && tunnel.credential !== "none" && !tunnel.reconnectNeeded;
  const hint = publications.failed ? "settings.error.generic"
    : !tunnel || tunnel.reconnectNeeded ? null
    : !tunnel.configured ? "settings.remote.publications.needsTunnel"
    : !canPublish ? "settings.remote.publications.needsToken"
    : publications.data === null ? "common.loading"
    : list.length === 0 ? "settings.remote.publications.empty" : "settings.remote.publications.footer";

  const remove = async (id: number) => {
    await cloudflareApi.unpublish(id);
    publications.set((current) => current?.filter((entry) => entry.id !== id) ?? null);
    setRemoving(null);
    onChanged?.();
    void publications.reload();
  };

  return (
    <div id="settings.remote.publications">
      <ListGroup anchor="settings.remote.publications" title={<span className={styles.groupTitle}>
        {t("settings.remote.publications")}
        {tunnel?.configured && <Button size="sm" variant="plain" icon={<Plus aria-hidden="true" />}
          disabled={!canPublish} onClick={() => setAdding(true)}>{t("settings.remote.add")}</Button>}
      </span>} footer={hint && t(hint)}>
        {list.map((p) => {
          const target = publicationTarget(p.routeId, routes);
          return <ListRow key={p.id} leading={<AppIcon icon={RadioTower} tone="orange" size={30} />}
            title={<a className={styles.link} href={p.url} target="_blank" rel="noreferrer noopener">{p.hostname}</a>}
            subtitle={"name" in target ? target.name : t(target.key)}
            trailing={<IconButton label={t("settings.remote.unpublishNamed", { name: p.hostname })} size="sm" variant="ghost"
              onClick={() => setRemoving(p)}><Trash2 aria-hidden="true" /></IconButton>}
          />;
        })}
      </ListGroup>
      {adding && <PublishDialog routes={(routes ?? []).filter((route) => route.enabled)} onCancel={() => setAdding(false)}
        onSave={async (body) => {
          const error = await attempt(() => cloudflareApi.publish(body));
          if (!error) {
            setAdding(false);
            onChanged?.();
            await publications.reload();
          }
          return error;
        }} />}
      {removing && <UnpublishDialog publication={removing} tunnel={tunnel}
        onCancel={() => setRemoving(null)} onConfirm={() => remove(removing.id)} />}
    </div>
  );
}
