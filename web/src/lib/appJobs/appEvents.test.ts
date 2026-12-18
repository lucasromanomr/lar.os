import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { EventHandlers, JobDto } from "@/api/appJobs";

const api = vi.hoisted(() => ({
  stream: true,
  jobs: vi.fn<() => Promise<JobDto[]>>(),
  handlers: null as EventHandlers | null,
  close: vi.fn(),
}));

vi.mock("@/api/appJobs", () => ({
  get canStreamEvents() {
    return api.stream;
  },
  jobsApi: { jobs: api.jobs },
  streamAppEvents: (handlers: EventHandlers) => ((api.handlers = handlers), api.close),
}));

const job = (id: number, phase: JobDto["phase"], progress = 0): JobDto => ({
  id, appId: "web", appName: "Web", appIcon: null, kind: "install", phase, progress, bytesDone: 0, bytesTotal: 0, message: "", error: null, errorCode: null, errorParams: {},
});

/** A promise and the function that settles it, for answers that come late. */
function later<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

const flush = () => new Promise((r) => setTimeout(r, 0));

async function load() {
  vi.resetModules();
  return import("./appEvents");
}

beforeEach(() => {
  api.stream = true;
  api.handlers = null;
  api.jobs.mockReset();
});

afterEach(() => vi.useRealTimers());

describe("app events", () => {
  it("keeps a live update newer than a late /jobs answer", async () => {
    const events = await load();
    const answer = later<JobDto[]>();
    api.jobs.mockReturnValue(answer.promise);
    const off = events.subscribe(() => {});
    api.handlers?.onOpen();
    api.handlers?.onJob(job(5, "done", 1));
    answer.resolve([job(5, "pulling", 0.2)]);
    await flush();
    expect(events.snapshot().jobs.get("web")?.phase).toBe("done");
    off();
  });

  it("keeps a new install ticket over an older completed job received from /jobs", async () => {
    const events = await load();
    const answer = later<JobDto[]>();
    api.jobs.mockReturnValue(answer.promise);
    const off = events.subscribe(() => {});
    api.handlers?.onOpen();
    events.noteStarted(job(12, "queued"));
    answer.resolve([job(11, "done", 1)]);
    await flush();
    expect(events.snapshot().jobs.get("web")).toMatchObject({ id: 12, phase: "queued" });
    off();
  });

  it("takes the /jobs answer when nothing came live meanwhile", async () => {
    const events = await load();
    api.jobs.mockResolvedValue([job(7, "starting", 0.8)]);
    const off = events.subscribe(() => {});
    api.handlers?.onJob(job(6, "done", 1));
    api.handlers?.onOpen();
    await flush();
    expect(events.snapshot().jobs.get("web")?.id).toBe(7);
    off();
  });

  it("never lets a queued ticket hide a job already reported", async () => {
    const events = await load();
    api.jobs.mockResolvedValue([]);
    const off = events.subscribe(() => {});
    api.handlers?.onJob(job(3, "pulling", 0.4));
    events.noteStarted(job(3, "queued"));
    expect(events.snapshot().jobs.get("web")?.phase).toBe("pulling");
    off();
  });

  it("reloads installed apps when the stream opens again", async () => {
    const events = await load();
    api.jobs.mockResolvedValue([]);
    const off = events.subscribe(() => {});
    api.handlers?.onOpen();
    const first = events.snapshot().appsVersion;
    api.handlers?.onError();
    api.handlers?.onOpen();
    expect(events.snapshot().appsVersion).toBe(first + 1);
    off();
  });

  it("stops polling after the last listener leaves", async () => {
    vi.useFakeTimers();
    api.stream = false;
    const events = await load();
    const answer = later<JobDto[]>();
    api.jobs.mockReturnValue(answer.promise);
    const off = events.subscribe(() => {});
    off();
    answer.resolve([]);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(api.jobs).toHaveBeenCalledTimes(1);
  });
});

describe("shared activity", () => {
  it("refreshes once at completion, never regresses to a late ticket, and refreshes after a direct save", async () => {
    const events = await load();
    const off = events.subscribe(() => {});
    api.handlers?.onJob(job(11, "done", 1));
    events.noteStarted(job(11, "queued"));
    api.handlers?.onJob(job(11, "done", 1));
    expect(events.snapshot().jobs.get("web")?.phase).toBe("done");
    expect(events.snapshot().appsVersion).toBe(1);
    events.notifyAppsChanged();
    expect(events.snapshot().appsVersion).toBe(2);
    off();
  });

  it("forgets a signed-out account's jobs and ignores its pending response", async () => {
    const events = await load();
    const late = later<JobDto[]>();
    api.jobs.mockReturnValue(late.promise);
    const off = events.subscribe(() => {});
    api.handlers?.onOpen();
    api.handlers?.onJob(job(3, "pulling", 0.3));
    off();
    const next = events.subscribe(() => {});
    late.resolve([job(4, "pulling", 0.9)]);
    await flush();
    expect(events.snapshot().jobs.size).toBe(0);
    next();
  });
});
