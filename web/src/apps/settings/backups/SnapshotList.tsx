import { useState } from "react";
import { backupsApi } from "@/api/backups";
import { AppTrialDialog } from "./AppTrialDialog";
import { ExportDriveDialog } from "./ExportDriveDialog";
import type { SnapshotDto } from "@/api/generated/SnapshotDto";
import { IconButton, ListGroup, ListRow, Menu } from "@/design";
import { Ellipsis } from "@/design/icons";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { formatWhen, subjectLabel } from "./backupText";

/** Where a restore goes: a new folder, or an app back in place. */
export type RestoreChoice = { snapshot: SnapshotDto; to: "folder" | "app" };

type Props = {
  planId: number;
  snapshots: readonly SnapshotDto[] | null;
  failed: boolean;
  busy: boolean;
  appNames: ReadonlyMap<string, string>;
  onRestore: (choice: RestoreChoice) => void;
};

/** The copies in the plan's folder, newest first, each with its restore choices. */
export function SnapshotList({ planId, snapshots, failed, busy, appNames, onRestore }: Props) {
  const [trial, setTrial] = useState<SnapshotDto | null>(null);
  const [exportId, setExportId] = useState<string | null>(null);
  const footer = failed ? t("settings.backups.copiesFailed") : t("settings.backups.copiesHint");
  return (
    <>
      <ListGroup title={t("settings.backups.copies")} footer={footer}>
        {snapshots === null && !failed && <ListRow title={t("common.loading")} />}
        {snapshots?.length === 0 && <ListRow title={t("settings.backups.noCopies")} />}
        {snapshots?.map((s) => {
          const name = subjectLabel(s.subject, appNames);
          const size = s.sizeBytes === null ? "" : ` · ${formatBytes(s.sizeBytes, locale)}`;
          const items = [{ label: t("settings.backups.restore.folderAction"), disabled: busy, onSelect: () => onRestore({ snapshot: s, to: "folder" }) }];
          if (s.subject.kind === "app" || s.subject.kind === "appSettings") {
            items.push({ label: t("settings.backups.restore.appAction", { name }), disabled: busy, onSelect: () => onRestore({ snapshot: s, to: "app" }) });
          }
          if (s.subject.kind === "app" && s.subject.name === "laros--memos"
            && s.paths.some((path) => path.endsWith("/AppData/laros--memos/data")
              || /\/Volumes\/[^/]+\/LarOS-laros--memos-[a-fA-F0-9]{16}\/data$/.test(path))) {
            items.push({ label: t("settings.backups.trial.title"), disabled: busy, onSelect: () => setTrial(s) });
          }
          items.push(
            { label: t("settings.backups.export.download"), disabled: busy, onSelect: () => backupsApi.downloadCopy(planId, s.id) },
            { label: t("settings.backups.export.drive"), disabled: busy, onSelect: () => setExportId(s.id) },
          );
          return (
            <ListRow key={s.id} title={name} subtitle={formatWhen(s.time, locale) + size}
              trailing={<Menu align="end" items={items}
                trigger={<IconButton label={t("settings.backups.restore.menu", { name })} size="sm" variant="ghost"><Ellipsis /></IconButton>} />} />
          );
        })}
      </ListGroup>
      {trial && <AppTrialDialog planId={planId} snapshot={trial} onClose={() => setTrial(null)} />}
      {exportId && <ExportDriveDialog planId={planId} snapshot={exportId} onClose={() => setExportId(null)} />}
    </>
  );
}
