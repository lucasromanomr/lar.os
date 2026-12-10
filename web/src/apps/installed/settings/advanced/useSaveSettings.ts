import { useState } from "react";
import { jobsApi, type AppSettingsDto, type AppSettingsPatch, type JobTicketDto } from "@/api/appJobs";
import { ApiError } from "@/api/client";
import { t } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";

/** What the person reads when a change is refused: the server's reason for a broken rule. */
export function failureText(e: unknown): string {
  if (e instanceof ApiError && e.code === "conflict") return t("installed.advanced.conflict", { detail: e.message });
  if (e instanceof ApiError && e.code === "invalid") return t("installed.advanced.invalid", { detail: e.message });
  return t("installed.actionFailed");
}

/** Shows a started job's progress right away, before the event stream reports it. */
export function noteJob(ticket: JobTicketDto | null): void {
  if (ticket) noteStarted(queuedJob(ticket, "reconfigure"));
}

/** Saves a settings patch of `appId`; answers the saved settings, or `null` after an error shown in `error`. */
export function useSaveSettings(appId: string) {
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const save = async (patch: AppSettingsPatch): Promise<AppSettingsDto | null> => {
    setSending(true);
    setError(null);
    try {
      const answer = await jobsApi.saveSettings(appId, patch);
      noteJob(answer.job);
      return answer.settings;
    } catch (e) {
      setError(failureText(e));
      return null;
    } finally {
      setSending(false);
    }
  };
  return { sending, error, save };
}
