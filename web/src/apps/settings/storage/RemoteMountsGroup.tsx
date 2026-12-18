import { Plus } from "@/design/icons";
import { useState } from "react";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import { remoteMountsApi } from "@/api/remoteMounts";
import { Button, Dialog, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { MountDialog } from "./MountDialog";
import { missingHelpers } from "./mountState";
import { RemoteMountRow } from "./RemoteMountRow";
import styles from "./Storage.module.css";
import { useRemoteMounts } from "./useRemoteMounts";

/** "Network locations": SMB and NFS shares mounted under Volumes, with add, edit and delete. */
export function RemoteMountsGroup() {
  const { list, failed, upsert, drop } = useRemoteMounts();
  const action = useAction();
  const [editing, setEditing] = useState<RemoteMountDto | "new" | null>(null);
  const [deleting, setDeleting] = useState<RemoteMountDto | null>(null);
  const helpers = list ? missingHelpers(list) : [];

  const toggle = (mount: RemoteMountDto) =>
    action.run(`mount:${mount.id}`, async () => upsert(await (mount.state === "mounted" ? remoteMountsApi.unmount(mount.id) : remoteMountsApi.mount(mount.id))));

  const confirmDelete = async () => {
    if (!deleting) return;
    const id = deleting.id;
    setDeleting(null);
    await action.run(`mount:${id}`, async () => {
      await remoteMountsApi.remove(id);
      drop(id);
    });
  };

  const footer = action.error ?? (failed ? t("common.loadFailed") : helpers.length > 0 ? t("settings.storage.remote.install", { pkgs: helpers.join(", ") }) : t("settings.storage.remote.hint"));
  return (
    <>
      <ListGroup anchor="settings.storage.remote" title={<span className={styles.groupTitle}>{t("settings.storage.remote")}
        <Button size="sm" icon={<Plus aria-hidden="true" />} disabled={!list} onClick={() => setEditing("new")}>{t("settings.storage.remote.add")}</Button></span>}
        footer={<span className={action.error ? styles.errorText : undefined}>{footer}</span>}>
        {list?.mounts.length === 0 && <ListRow title={t("settings.storage.remote.empty")} subtitle={t("settings.storage.remote.emptyHint")} />}
        {list?.mounts.map((mount) => (
          <RemoteMountRow key={mount.id} mount={mount} busy={action.busy === `mount:${mount.id}`}
            onToggle={() => void toggle(mount)} onEdit={() => setEditing(mount)} onDelete={() => setDeleting(mount)} />
        ))}
      </ListGroup>
      {editing !== null && (
        <MountDialog key={editing === "new" ? "new" : editing.id} target={editing} onClose={() => setEditing(null)} onSaved={upsert} />
      )}
      <Dialog open={deleting !== null} onOpenChange={(open) => !open && setDeleting(null)}
        title={t("settings.storage.remote.deleteTitle", { name: deleting?.name ?? "" })}
        description={t("settings.storage.remote.deleteBody")}
        actions={<>
          <Button variant="plain" onClick={() => setDeleting(null)}>{t("settings.cancel")}</Button>
          <Button variant="danger" onClick={() => void confirmDelete()}>{t("settings.storage.remote.delete")}</Button>
        </>} />
    </>
  );
}
