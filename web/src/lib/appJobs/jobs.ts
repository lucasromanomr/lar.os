// Pure rules for app jobs as the UI sees them: which job is current for an app, whether it is
// still running and how far along it is.
import type { JobDto } from "@/api/appJobs";
import type { JobPhaseDto } from "@/api/generated/JobPhaseDto";

/** Latest job per app id. */
export type JobsByApp = ReadonlyMap<string, JobDto>;

/** Phases after which a job never moves again. */
export function isFinished(phase: JobPhaseDto): boolean {
  return phase === "done" || phase === "failed";
}

/** How far along a phase is: waiting, working, or finished. Jobs never go back a step. */
function stage(phase: JobPhaseDto): number {
  if (phase === "queued") return 0;
  return isFinished(phase) ? 2 : 1;
}

/**
 * Whether snapshot `next` may replace `current`: a newer job (higher id), or the same job at
 * the same stage or further. A queued ticket never hides a job the server already reported on.
 */
export function supersedes(next: JobDto, current: JobDto): boolean {
  if (next.id !== current.id) return next.id > current.id;
  return stage(next.phase) >= stage(current.phase);
}

/** Folds one job snapshot into the map; a snapshot that does not supersede the current one is ignored. */
export function applyJob(jobs: JobsByApp, job: JobDto): JobsByApp {
  const current = jobs.get(job.appId);
  if (current && !supersedes(job, current)) return jobs;
  const next = new Map(jobs);
  next.set(job.appId, job);
  return next;
}

/** Map of a full `/jobs` list, keeping the newest job of each app. */
export function fromList(list: readonly JobDto[]): JobsByApp {
  return list.reduce<JobsByApp>(applyJob, new Map());
}

/**
 * Folds a `/jobs` answer into what is known. Apps in `touched` got live updates while the request
 * was out, so the answer may be older than them: their job moves only to a newer job or a later
 * stage. Every other app takes the answer as it is.
 */
export function mergeList(current: JobsByApp, answer: JobsByApp, touched: ReadonlySet<string>): JobsByApp {
  const next = new Map(answer);
  for (const appId of touched) {
    const live = current.get(appId);
    const listed = answer.get(appId);
    if (!live) continue;
    const newer = listed && (listed.id > live.id || (listed.id === live.id && stage(listed.phase) > stage(live.phase)));
    if (!newer) next.set(appId, live);
  }
  return next;
}

/** The app's job while it runs; finished jobs do not count. */
export function activeJob(jobs: JobsByApp, appId: string): JobDto | undefined {
  const job = jobs.get(appId);
  return job && !isFinished(job.phase) ? job : undefined;
}

/** Whether any job is still running: the mock poller slows down when none is. */
export function anyActive(jobs: JobsByApp): boolean {
  return [...jobs.values()].some((job) => !isFinished(job.phase));
}

/** Progress in percent, 0 to 100. */
export function percent(job: JobDto): number {
  return Math.round(Math.min(1, Math.max(0, job.progress)) * 100);
}

/** Translation key of a job's phase. */
export function phaseKey(phase: JobPhaseDto) {
  return `jobs.phase.${phase}` as const;
}

/** New installations that do not have a row in the server's installed list yet. */
export function pendingInstalls(jobs: JobsByApp, installed: readonly { id: string }[]): JobDto[] {
  const visible = new Set(installed.map((app) => app.id));
  return [...jobs.values()].filter((job) => job.kind === "install" && !isFinished(job.phase) && !visible.has(job.appId));
}
