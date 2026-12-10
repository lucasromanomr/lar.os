import type { JobDto, JobTicketDto } from "@/api/appJobs";
import type { JobKindDto } from "@/api/generated/JobKindDto";

/** How a job's app is shown before the server reports on it. */
export type QueuedLabel = { name: string; icon?: string | null };

/** The job a fresh ticket stands for until the server reports on it. */
export function queuedJob(ticket: JobTicketDto, kind: JobKindDto, label?: QueuedLabel): JobDto {
  return {
    id: ticket.jobId,
    appId: ticket.appId,
    appName: label?.name ?? ticket.appId,
    appIcon: label?.icon ?? null,
    kind,
    phase: "queued",
    progress: 0,
    bytesDone: 0,
    bytesTotal: 0,
    message: "",
    error: null,
    errorCode: null,
    errorParams: {},
  };
}
