// One shared feed of app jobs and container changes for the whole UI. It opens a single
// EventSource while anyone listens, reloads `/jobs` whenever the stream (re)opens or breaks,
// and retries with a growing delay. In mock mode, where there is no stream, it polls `/jobs`.
import { canStreamEvents, jobsApi, streamAppEvents, type JobDto } from "@/api/appJobs";
import { anyActive, applyJob, fromList, isFinished, type JobsByApp } from "./jobs";

/** What listeners see: jobs per app, and a counter that moves whenever installed apps may have changed. */
export type AppEventsState = { jobs: JobsByApp; appsVersion: number };

let state: AppEventsState = { jobs: new Map(), appsVersion: 0 };
const listeners = new Set<() => void>();
let stop: (() => void) | null = null;

function publish(next: AppEventsState): void {
  state = next;
  for (const listener of listeners) listener();
}

function onJob(job: JobDto): void {
  const before = state.jobs.get(job.appId);
  const finishedNow = isFinished(job.phase) && (!before || before.id !== job.id || !isFinished(before.phase));
  publish({ jobs: applyJob(state.jobs, job), appsVersion: state.appsVersion + (finishedNow ? 1 : 0) });
}

async function reloadJobs(): Promise<void> {
  try {
    const next = fromList(await jobsApi.jobs());
    const wasActive = [...state.jobs.values()].filter((job) => !isFinished(job.phase));
    const ended = wasActive.some((job) => isFinished(next.get(job.appId)?.phase ?? "done"));
    publish({ jobs: next, appsVersion: state.appsVersion + (ended ? 1 : 0) });
  } catch {
    // Keep what we had; the next open or poll tries again.
  }
}

function connectStream(): () => void {
  let closeSource: (() => void) | null = null;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let delay = 1_000;
  const open = () => {
    closeSource = streamAppEvents({
      onJob,
      onApp: () => publish({ ...state, appsVersion: state.appsVersion + 1 }),
      onOpen: () => {
        delay = 1_000;
        void reloadJobs();
      },
      onError: () => {
        void reloadJobs();
        retry = setTimeout(open, delay);
        delay = Math.min(delay * 2, 30_000);
      },
    });
  };
  open();
  return () => {
    clearTimeout(retry);
    closeSource?.();
  };
}

function connectPolling(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const tick = async () => {
    await reloadJobs();
    timer = setTimeout(tick, anyActive(state.jobs) ? 500 : 2_000);
  };
  void tick();
  return () => clearTimeout(timer);
}

/** Subscribes to changes; the feed runs while at least one subscriber is left. */
export function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  if (!stop) stop = canStreamEvents ? connectStream() : connectPolling();
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0 && stop) {
      stop();
      stop = null;
    }
  };
}

export function snapshot(): AppEventsState {
  return state;
}

/** Records a job the UI just started, so its progress shows before the first event arrives. */
export function noteStarted(job: JobDto): void {
  onJob(job);
}
