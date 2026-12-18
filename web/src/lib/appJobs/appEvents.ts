// One shared feed of app jobs and container changes for the whole UI. It opens a single
// EventSource while anyone listens, reloads `/jobs` whenever the stream (re)opens or breaks,
// and retries with a growing delay. In mock mode, where there is no stream, it polls `/jobs`.
import { canStreamEvents, jobsApi, streamAppEvents, type JobDto, type PresenceEventDto } from "@/api/appJobs";
import { anyActive, applyJob, fromList, isFinished, mergeList, type JobsByApp } from "./jobs";

/** What listeners see: jobs per app, and a counter that moves whenever installed apps may have changed. */
export type AppEventsState = { jobs: JobsByApp; appsVersion: number };

let state: AppEventsState = { jobs: new Map(), appsVersion: 0 };
const listeners = new Set<() => void>();
const presenceListeners = new Set<(event: PresenceEventDto) => void>();
let stop: (() => void) | null = null;
// When each app last got a live job update, on a counter that moves with every update: a `/jobs`
// answer must not undo updates that arrived while it was on its way.
let clock = 0;
let lastRead = 0;
const updatedAt = new Map<string, number>();

function publish(next: AppEventsState): void {
  state = next;
  for (const listener of listeners) listener();
}

/** Refreshes shared app data after a change that has no background job. */
export function notifyAppsChanged(): void {
  publish({ ...state, appsVersion: state.appsVersion + 1 });
}

function onJob(job: JobDto): void {
  const jobs = applyJob(state.jobs, job);
  if (jobs === state.jobs) return;
  updatedAt.set(job.appId, ++clock);
  const before = state.jobs.get(job.appId);
  const finishedNow = isFinished(job.phase) && (!before || before.id !== job.id || !isFinished(before.phase));
  publish({ jobs, appsVersion: state.appsVersion + (finishedNow ? 1 : 0) });
}

async function reloadJobs(): Promise<void> {
  const ticket = ++lastRead;
  const since = clock;
  try {
    const answer = fromList(await jobsApi.jobs());
    if (ticket !== lastRead) return;
    const touched = new Set([...updatedAt].filter(([, at]) => at > since).map(([appId]) => appId));
    const next = mergeList(state.jobs, answer, touched);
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
  let opened = false;
  const open = () => {
    closeSource = streamAppEvents({
      onJob,
      onApp: notifyAppsChanged,
      onPresence: (event) => {
        for (const listener of presenceListeners) listener(event);
      },
      onOpen: () => {
        delay = 1_000;
        // After a break, containers may have changed unseen: installed apps reload too.
        if (opened) notifyAppsChanged();
        opened = true;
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
  let stopped = false;
  const tick = async () => {
    await reloadJobs();
    // The last listener may have left while the request was out: no new round then.
    if (!stopped) timer = setTimeout(tick, anyActive(state.jobs) ? 500 : 2_000);
  };
  void tick();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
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
      lastRead += 1;
      updatedAt.clear();
      state = { jobs: new Map(), appsVersion: 0 };
    }
  };
}

/**
 * Hears `presence` events while the feed runs (never in mock mode, which polls). It does not
 * keep the feed open by itself: pair it with `subscribe`.
 */
export function onPresenceEvent(listener: (event: PresenceEventDto) => void): () => void {
  presenceListeners.add(listener);
  return () => {
    presenceListeners.delete(listener);
  };
}

export function snapshot(): AppEventsState {
  return state;
}

/** Records a job the UI just started, so its progress shows before the first event arrives. */
export function noteStarted(job: JobDto): void {
  onJob(job);
}
