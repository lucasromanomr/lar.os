import type { JobDto, JobTicketDto } from "@/api/appJobs";
import type { JobKindDto } from "@/api/generated/JobKindDto";

/** The job a fresh ticket stands for until the server reports on it. */
export function queuedJob(ticket: JobTicketDto, kind: JobKindDto): JobDto {
  return { id: ticket.jobId, appId: ticket.appId, kind, phase: "queued", progress: 0, bytesDone: 0, bytesTotal: 0, message: "", error: null, errorCode: null, errorParams: {} };
}
