import type { JobTicketDto } from "@/api/appJobs";
import { apiErrorText, ruleError } from "@/api/errorKey";
import { t } from "@/i18n";
import { JobProgress } from "@/lib/appJobs/JobProgress";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import type { SaveState } from "./advanced/useSaveSettings";
import styles from "./AppSettings.module.css";

/** Acknowledge a save at the action, even when the app's job log is behind this sheet. */
export function SaveFeedback({ state, changed }: { state: SaveState; changed: boolean }) {
  if (state === "idle") return null;
  if (state === "sending") return <span role="status">{t("installed.settings.saving")}</span>;
  if (state === "saved") return changed ? null : <Saved />;
  if ("error" in state) return <span className={styles.error} role="alert">{state.error}</span>;
  return <JobFeedback ticket={state} changed={changed} />;
}

function Saved() {
  return <span role="status">{t("installed.settings.saved")}</span>;
}

function JobFeedback({ ticket, changed }: { ticket: JobTicketDto; changed: boolean }) {
  const job = useAppEvents().jobs.get(ticket.appId);
  if (job?.id !== ticket.jobId) return null;
  if (job.phase === "done") return changed ? null : <Saved />;
  if (job.phase === "failed") {
    const text = job.errorCode
      ? apiErrorText(ruleError(job.errorCode, job.errorParams), {}, "installed.settings.saveFailed")
      : t("installed.settings.saveFailed");
    return <span className={styles.error} role="alert">{text}</span>;
  }
  return <div role="status"><JobProgress job={job} compact /></div>;
}
