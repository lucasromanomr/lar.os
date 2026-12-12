import { backupsApi } from "@/api/backups";
import type { FileEntry } from "@/api/files";
import type { PlanDto } from "@/api/generated/PlanDto";
import { requestOpenApp } from "@/apps/openRequests";
import { openSettingsPage } from "@/apps/settings/navigation";
import { Button, EmptyState, ListGroup, ListRow, LoadingView, Select, Sheet, SheetPage, Spinner } from "@/design";
import { Check, CircleAlert, History } from "@/design/icons";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { useAsync } from "@/lib/useAsync";
import { openFilesAt, parentOf } from "../../openFilesAt";
import { FileIcon } from "../FileIcon";
import { useFileVersions } from "./useFileVersions";

type Props = { entry: FileEntry; onClose: () => void };
const dates = new Intl.DateTimeFormat(locale, { dateStyle: "short" });
const times = new Intl.DateTimeFormat(locale, { timeStyle: "medium" });

function Retry({ message, reload }: { message: string; reload: () => void }) {
  return <div role="alert">
    <EmptyState icon={CircleAlert} title={message} actions={<Button onClick={reload}>{t("common.retry")}</Button>} />
  </div>;
}

/** Restore any version to a separate folder without replacing the source. */
export function FileVersionsSheet({ entry, onClose }: Props) {
  const overview = useAsync("plans", backupsApi.overview);
  const { data } = overview;
  const settings = () => {
    onClose();
    openSettingsPage("backups");
    requestOpenApp("settings");
  };
  const header = <ListGroup>
    <ListRow leading={<FileIcon entry={entry} size={40} />} title={entry.name} subtitle={parentOf(entry.path) || t("files.home")} />
  </ListGroup>;
  let content;
  if (overview.loading) content = <LoadingView label={t("common.loading")} />;
  else if (!data) content = <Retry message={t("files.versions.loadFailed")} reload={overview.reload} />;
  else if (!data.available || !data.plans.length) {
    content = <EmptyState icon={History} title={t(data.available ? "files.versions.noPlans" : "settings.backups.engineTitle")}
      description={t("files.versions.setupHint")} actions={<Button onClick={settings}>{t("files.versions.setup")}</Button>} />;
  } else if (data.busy) content = <Retry message={t("errors.backupAlreadyRunning")} reload={overview.reload} />;
  else content = <Versions plans={data.plans} entry={entry} onClose={onClose} />;
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()} title={t("files.versions.title")} closeLabel={t("common.close")}>
      <SheetPage active>{header}{content}</SheetPage>
    </Sheet>
  );
}

function Versions({ entry, plans, onClose }: Props & { plans: PlanDto[] }) {
  const { versions, pending, restore, failure, plan, changePlan, copy, reload } = useFileVersions(plans, entry.path);
  if (copy) {
    const showCopy = () => {
      onClose();
      openFilesAt(parentOf(copy), copy);
    };
    return <div role="status">
      <EmptyState icon={Check} title={t("files.versions.done")} description={parentOf(copy)}
        actions={<Button variant="primary" onClick={showCopy}>{t("files.versions.show")}</Button>} />
    </div>;
  }
  const items = versions.data?.items;
  return (
    <>
      <Select label={t("files.versions.plan")} value={String(plan)} onChange={changePlan} disabled={pending !== null || versions.loading}
        options={plans.map((p) => ({ label: p.settings.name, value: String(p.id) }))} />
      {versions.loading ? <LoadingView label={t("files.versions.searching")} /> :
        failure || !items ? <Retry message={failure ?? versions.data?.error ?? t("files.versions.loadFailed")} reload={reload} /> :
        items.length === 0 ? <EmptyState icon={History} title={t("files.versions.none")} description={t("files.versions.noMatch")} /> :
        <ListGroup title={t("files.versions.copies")} footer={t("files.versions.hint")}>
          {items.map((item) => {
            const stamp = new Date(item.time);
            const date = dates.format(stamp);
            const time = times.format(stamp);
            return (
              <ListRow key={item.snapshot} title={date} subtitle={`${time} · ${formatBytes(item.sizeBytes, locale)}`} trailing={
                <Button onClick={() => void restore(item.snapshot)} disabled={pending !== null} aria-label={t("files.versions.restoreAt", { time: `${date} ${time}` })}>
                  {pending === item.snapshot ? <Spinner size={16} label={t("files.versions.restoring")} /> : t("files.versions.restore")}
                </Button>
              } />
            );
          })}
        </ListGroup>}
    </>
  );
}
