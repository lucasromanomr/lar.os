import { useEffect, useState } from "react";
import { canStreamEvents, jobsApi, streamJobLog, type JobDto, type JobLogLineDto } from "@/api/appJobs";
import { isFinished } from "./jobs";
import { mergeLines } from "./jobLog";

/** A job's log on screen: its lines, the job once known, and whether the log is complete. */
export type JobLogState = {
  lines: readonly JobLogLineDto[];
  job: JobDto | null;
  /** The job ended: no more lines will come. */
  ended: boolean;
  /** The log could not be read (the job is unknown, or the server is away). */
  failed: boolean;
};

const EMPTY: JobLogState = { lines: [], job: null, ended: false, failed: false };
/** Mock mode polls; a broken stream comes back after this pause. */
const POLL_MS = 700;
const RETRY_MS = 2_000;

/**
 * Follows job `jobId`'s log: the kept lines, then live ones over SSE (polling in mock mode),
 * until the job ends. A broken stream reloads the log and opens again. `null` follows nothing.
 */
export function useJobLog(jobId: number | null): JobLogState {
  const [state, setState] = useState<{ jobId: number | null; log: JobLogState }>({ jobId, log: EMPTY });
  const log = state.jobId === jobId ? state.log : EMPTY;

  useEffect(() => {
    if (jobId === null) return undefined;
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let close = () => {};
    const update = (change: (old: JobLogState) => JobLogState) =>
      live && setState((old) => ({ jobId, log: change(old.jobId === jobId ? old.log : EMPTY) }));
    const load = () =>
      jobsApi.jobLog(jobId).then(
        (answer) => {
          const ended = isFinished(answer.job.phase);
          update((old) => ({ lines: mergeLines(old.lines, answer.lines), job: answer.job, ended, failed: false }));
          return ended;
        },
        () => (update((old) => ({ ...old, failed: true })), true),
      );
    const poll = () => void load().then((ended) => live && !ended && (timer = setTimeout(poll, POLL_MS)));
    const open = () => {
      close = streamJobLog(jobId, {
        onLine: (line) => update((old) => ({ ...old, lines: mergeLines(old.lines, [line]), failed: false })),
        onDone: (job) => update((old) => ({ ...old, job: job ?? old.job, ended: true })),
        onError: () => void load().then((ended) => live && !ended && (timer = setTimeout(open, RETRY_MS))),
      });
    };
    if (canStreamEvents) open();
    else poll();
    return () => {
      live = false;
      clearTimeout(timer);
      close();
    };
  }, [jobId]);

  return log;
}
