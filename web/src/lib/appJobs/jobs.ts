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

/**
 * Folds one job snapshot into the map. A newer job (higher id) replaces an older one for the
 * same app; a snapshot of an older job never overwrites a newer one.
 */
export function applyJob(jobs: JobsByApp, job: JobDto): JobsByApp {
  const current = jobs.get(job.appId);
  if (current && current.id > job.id) return jobs;
  const next = new Map(jobs);
  next.set(job.appId, job);
  return next;
}

/** Map of a full `/jobs` list, keeping the newest job of each app. */
export function fromList(list: readonly JobDto[]): JobsByApp {
  return list.reduce<JobsByApp>(applyJob, new Map());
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
