import { useState } from "react";
import { jobsApi, type AppSettingsDto, type AppSettingsPatch, type JobTicketDto } from "@/api/appJobs";
import { apiErrorText } from "@/api/errorKey";
import { noteStarted, notifyAppsChanged } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";

/** What the person reads when a change is refused: the broken rule, in their language. */
export function failureText(e: unknown): string {
  return apiErrorText(e, { conflict: "installed.advanced.conflict", invalid: "installed.advanced.invalid" }, "installed.actionFailed");
}

/** A job ticket acknowledges the request. Only the end of that job confirms the change. */
export type SaveState = "idle" | "sending" | "saved" | JobTicketDto | { error: string };

/** Saves a settings patch or Compose change and reports the outcome to the active page. */
export function useSaveSettings(appId: string) {
  const [state, setState] = useState<SaveState>("idle");
  const run = async <T,>(call: () => Promise<T>, ticket: (answer: T) => JobTicketDto | null) => {
    setState("sending");
    try {
      const answer = await call();
      const job = ticket(answer);
      if (job) noteStarted(queuedJob(job, "reconfigure"));
      else notifyAppsChanged();
      setState(job ?? "saved");
      return answer;
    } catch (e) {
      setState({ error: failureText(e) });
      return null;
    }
  };
  const save = async (patch: AppSettingsPatch): Promise<AppSettingsDto | null> => {
    const answer = await run(() => jobsApi.saveSettings(appId, patch), (result) => result.job);
    return answer?.settings ?? null;
  };
  const saveCompose = (yaml: string | null) => run(
    () => yaml === null ? jobsApi.resetCompose(appId) : jobsApi.saveCompose(appId, yaml),
    (job) => job,
  );
  const moveData = (uuid: string) => run(() => jobsApi.moveData(appId, uuid), (job) => job);
  return { sending: state === "sending", state, save, saveCompose, moveData };
}
