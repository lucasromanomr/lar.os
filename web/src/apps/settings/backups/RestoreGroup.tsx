import type { RestoreDto } from "@/api/generated/RestoreDto";
import { AppIcon, Button, ListGroup, ListRow, Spinner } from "@/design";
import { History } from "@/design/icons";
import { t } from "@/i18n";
import { openFilesAt } from "../../files/openFilesAt";
import { failureText, subjectLabel } from "./backupText";
import styles from "./Backups.module.css";

type Props = {
  restore: RestoreDto;
  appNames: ReadonlyMap<string, string>;
};

/** The last restore: going on, done (and where to), or why it failed. */
export function RestoreGroup({ restore, appNames }: Props) {
  const name = subjectLabel(restore.subject, appNames);
  const { folder, settingsFile } = restore;
  const recovery = restore.planId === null;
  const preparing = recovery && restore.subject.kind === "system";
  const destination = folder
    ? t("settings.backups.restore.toFolder", { folder })
    : t(preparing ? "settings.backups.recovery.private" : "settings.backups.restore.inPlace");
  const subtitle = restore.state === "failed" ? failureText(restore.code) : destination;
  const title = {
    running: t(preparing ? "settings.backups.recovery.preparing" : "settings.backups.restore.running", { name }),
    done: t(settingsFile ? "settings.backups.recovery.ready" : "settings.backups.restore.done", { name }),
    failed: t("settings.backups.restore.failed", { name }),
  }[restore.state];
  const showFolder = recovery && folder && restore.state === "done";
  return (
    <ListGroup title={t("settings.backups.restore.title")}>
      <ListRow leading={<AppIcon icon={History} tone={restore.state === "failed" ? "red" : "blue"} size={30} />}
        title={title} subtitle={subtitle} trailing={restore.state === "running" ? <Spinner label={title} /> : undefined} />
      {settingsFile && (
        <div className={styles.recoveryResult}>
          <p className={styles.note}>{t("settings.backups.recovery.offline")}</p>
          <pre className={styles.recoveryCommands}><code>{
            ["sudo systemctl stop lar", `sudo /opt/lar/bin/lar recover settings '${settingsFile.replaceAll("'", "'\\''")}'`,
              "sudo systemctl start lar"].join("\n")
          }</code></pre>
        </div>
      )}
      {showFolder && (
        <ListRow title={t((restore.subject.kind === "app" || restore.subject.kind === "appSettings") ? "settings.backups.recovery.appNext" : "settings.backups.recovery.filesNext")}
          trailing={<Button onClick={() => openFilesAt(folder)}>{t("settings.backups.recovery.openFiles")}</Button>} />
      )}
    </ListGroup>
  );
}
