// One shared list of app icons for the whole UI: loaded from `/presence`, then kept current by
// live `presence` events. It reloads whenever installed apps may have changed (a job ended,
// the stream reopened) and, in mock mode where nothing streams, whenever jobs move.
import { canStreamEvents, jobsApi, type AppPresenceDto, type PresenceEventDto } from "@/api/appJobs";
import { onPresenceEvent, snapshot as eventsSnapshot, subscribe as subscribeEvents } from "./appEvents";
import { applyPresenceEvent, mergePresence } from "./presence";

/** What `usePresence` gives: every icon, whether Docker answered, and whether the first load came. */
export type PresenceState = { apps: readonly AppPresenceDto[]; dockerAvailable: boolean; loaded: boolean };

let state: PresenceState = { apps: [], dockerAvailable: true, loaded: false };
const listeners = new Set<() => void>();
let stop: (() => void) | null = null;
// When each app last got a live event, on a counter that moves with every event: a `/presence`
// answer must not undo events that arrived while it was on its way.
let clock = 0;
const updatedAt = new Map<string, number>();
let loading = false;
let again = false;

function publish(next: PresenceState): void {
  state = next;
  for (const listener of listeners) listener();
}

function onLive(event: PresenceEventDto): void {
  updatedAt.set(event.appId, ++clock);
  publish({ ...state, apps: applyPresenceEvent(state.apps, event) });
}

/** Loads `/presence`; a call while one is out runs once more after it. */
async function reload(): Promise<void> {
  if (loading) {
    again = true;
    return;
  }
  loading = true;
  const since = clock;
  try {
    const answer = await jobsApi.presence();
    const touched = new Set([...updatedAt].filter(([, at]) => at > since).map(([appId]) => appId));
    publish({ apps: mergePresence(state.apps, answer.apps, touched), dockerAvailable: answer.dockerAvailable, loaded: true });
  } catch {
    // Keep what we had; the next change tries again.
  } finally {
    loading = false;
    if (again && stop) {
      again = false;
      void reload();
    }
  }
}

function connect(): () => void {
  let seen = eventsSnapshot();
  const offEvents = subscribeEvents(() => {
    const next = eventsSnapshot();
    const changed = canStreamEvents ? next.appsVersion !== seen.appsVersion : next !== seen;
    seen = next;
    if (changed) void reload();
  });
  const offPresence = onPresenceEvent(onLive);
  void reload();
  return () => {
    offEvents();
    offPresence();
  };
}

/** Subscribes to changes; the store follows the server while at least one subscriber is left. */
export function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  if (!stop) stop = connect();
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0 && stop) {
      stop();
      stop = null;
    }
  };
}

export function snapshot(): PresenceState {
  return state;
}
