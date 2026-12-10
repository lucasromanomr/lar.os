import { Download, Ellipsis, History, Trash2 } from "@/design/icons";
import { useState } from "react";
import { jobsApi, type AppUpdateDto, type JobTicketDto } from "@/api/appJobs";
import type { AppDto } from "@/api/apps";
import { ApiError } from "@/api/client";
import type { JobKindDto } from "@/api/generated/JobKindDto";
import { Button, IconButton, Menu } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import { onlyNewBuilds } from "../versions/versions";
import { RemoveDialog } from "./RemoveDialog";
import { UpdateApprovalSheet } from "./UpdateApprovalSheet";

type Props = {
  app: AppDto;
  update: AppUpdateDto | undefined;
  /** A job already runs for this app: nothing else may start. */
  busy: boolean;
  onNotice: (notice: MessageKey | null) => void;
  /** Narrow header: the update button shrinks to an icon with its text as the tooltip. */
  compact?: boolean;
};

/** Update, roll back and remove for one app; each starts a job that the pane then follows. */
export function Maintenance({ app, update, busy, onNotice, compact }: Props) {
  const [removing, setRemoving] = useState(false);
  const [approving, setApproving] = useState(false);

  const start = (kind: JobKindDto, call: () => Promise<JobTicketDto>) => {
    onNotice(null);
    call().then(
      (ticket) => noteStarted(queuedJob(ticket, kind)),
      (e: unknown) => onNotice(kind === "rollback" && e instanceof ApiError && e.status === 404 ? "installed.rollbackNone" : "installed.actionFailed"),
    );
  };

  // An update that needs the user's approval asks first; the others start at once.
  const startUpdate = () => (update?.approvalRequired ? setApproving(true) : start("update", () => jobsApi.update(app.id)));

  return (
    <>
      {update && (compact ? (
        <IconButton label={updateLabel(update)} size="sm" variant="accent" disabled={busy} onClick={startUpdate}>
          <Download aria-hidden="true" />
        </IconButton>
      ) : (
        <Button size="sm" variant="primary" disabled={busy} icon={<Download aria-hidden="true" />} onClick={startUpdate}>
          {updateLabel(update)}
        </Button>
      ))}
      <Menu
        align="end"
        trigger={
          <IconButton label={t("installed.moreActions")} size={compact ? "sm" : "md"}>
            <Ellipsis aria-hidden="true" />
          </IconButton>
        }
        items={[
          { label: t("installed.rollback"), icon: <History aria-hidden="true" />, disabled: busy, onSelect: () => start("rollback", () => jobsApi.rollback(app.id)) },
          { kind: "separator" },
          { label: t("installed.remove"), icon: <Trash2 aria-hidden="true" />, danger: true, disabled: busy, onSelect: () => setRemoving(true) },
        ]}
      />
      <RemoveDialog app={app} open={removing} onOpenChange={setRemoving} />
      {update?.approvalRequired && <UpdateApprovalSheet app={app} update={update} open={approving} onOpenChange={setApproving} />}
    </>
  );
}

function updateLabel(update: AppUpdateDto): string {
  if (update.storeVersion) return t("installed.update", { version: update.storeVersion });
  return onlyNewBuilds(update.services) ? t("installed.versions.updateBuild") : t("installed.updateBadge");
}
