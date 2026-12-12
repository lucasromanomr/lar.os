import { useCallback, useEffect, useState } from "react";
import { backupsApi } from "@/api/backups";
import type { BackupReplicaDto } from "@/api/generated/BackupReplicaDto";
import { Button, ListGroup, ListRow } from "@/design";
import { locale, t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { BUSY_REFRESH_MS, formatWhen } from "./backupText";
import { ReplicaDialog } from "./ReplicaDialog";
import styles from "./Backups.module.css";

function progress(info: BackupReplicaDto) {
  const counts = { pending: info.pending.toLocaleString(locale), sent: info.sent.toLocaleString(locale) };
  if (info.sending) return t("settings.backups.replica.sending", counts);
  if (info.retryAt) return t("settings.backups.replica.paused", { ...counts, when: formatWhen(info.retryAt, locale) });
  if (info.pending) return t("settings.backups.replica.pending", counts);
  if (info.lastSent) return t("settings.backups.replica.sent", { ...counts, when: formatWhen(info.lastSent, locale) });
  return t("settings.backups.replica.next");
}

/** The local run can finish successfully even when the second destination is offline. */
export function ReplicaGroup({ planId, busy }: { planId: number; busy: boolean }) {
  const load = useCallback(async () => ({ info: await backupsApi.replica(planId) }), [planId]);
  const { data, failed, reload } = useResource(load);
  const action = useAction();
  const [editing, setEditing] = useState(false);
  const info = data?.info;
  const pending = !!info?.pending;
  useEffect(() => {
    if (!pending && !busy) return;
    const timer = setInterval(() => void reload(), BUSY_REFRESH_MS);
    return () => clearInterval(timer);
  }, [pending, busy, reload]);

  if (failed) return <Button onClick={() => void reload()}>{t("settings.backups.replica.reload")}</Button>;
  if (!data) return <p className={styles.note}>{t("common.loading")}</p>;
  const disabled = busy || !!action.busy || !!info?.sending;
  const retry = () => void action.run("retry", async () => {
    await backupsApi.retryReplica(planId);
    await reload();
  });
  return (
    <>
      <ListGroup title={t("settings.backups.replica.title")} footer={info
        ? <span className={styles.replicaPath}>{t("settings.backups.replica.recover", { folder: info.folder })}</span>
        : t("settings.backups.replica.hint")}>
        <ListRow title={info?.driveName ?? t("settings.backups.replica.off")}
          subtitle={info && t("settings.backups.replica.keep", { count: info.keepLast.toLocaleString(locale) })}
          trailing={<Button size="sm" disabled={disabled} onClick={() => { action.clearError(); setEditing(true); }}>
            {t(info ? "settings.backups.replica.manage" : "settings.backups.replica.enable")}
          </Button>} />
        {info && <ListRow title={t("settings.backups.replica.delivery")}
          subtitle={<span role="status">{progress(info)}</span>} />}
        {info && info.missed > 0 && <ListRow title={t("settings.backups.replica.expired")}
          subtitle={t("settings.backups.replica.missed", { count: info.missed.toLocaleString(locale) })} />}
        {pending && !info.sending && <ListRow title={t("settings.backups.replica.queue")}
          trailing={<Button size="sm" disabled={disabled} onClick={retry}>{t("common.retry")}</Button>} />}
      </ListGroup>
      {action.error && <p className={styles.error} role="alert">{action.error}</p>}
      {editing && <ReplicaDialog planId={planId} info={info ?? null} onClose={() => setEditing(false)} reload={reload} />}
    </>
  );
}
