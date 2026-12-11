import type { RestoreDto } from "@/api/generated/RestoreDto";
import { AppIcon, ListGroup, ListRow, Spinner } from "@/design";
import { History } from "@/design/icons";
import { t } from "@/i18n";
import { failureText, subjectLabel } from "./backupText";

type Props = {
  restore: RestoreDto;
  appNames: ReadonlyMap<string, string>;
};

/** The last restore: going on, done (and where to), or why it failed. */
export function RestoreGroup({ restore, appNames }: Props) {
  const name = subjectLabel(restore.subject, appNames);
  const subtitle = restore.state === "failed"
    ? failureText(restore.code)
    : restore.folder
      ? t("settings.backups.restore.toFolder", { folder: restore.folder })
      : t("settings.backups.restore.inPlace");
  const title = {
    running: t("settings.backups.restore.running", { name }),
    done: t("settings.backups.restore.done", { name }),
    failed: t("settings.backups.restore.failed", { name }),
  }[restore.state];
  return (
    <ListGroup title={t("settings.backups.restore.title")}>
      <ListRow leading={<AppIcon icon={History} tone={restore.state === "failed" ? "red" : "blue"} size={30} />}
        title={title} subtitle={subtitle} trailing={restore.state === "running" ? <Spinner label={title} /> : undefined} />
    </ListGroup>
  );
}
