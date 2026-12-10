import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AppPresenceDto, EventHandlers, JobDto, PresenceOverviewDto } from "@/api/appJobs";

const api = vi.hoisted(() => ({
  jobs: vi.fn<() => Promise<JobDto[]>>(),
  presence: vi.fn<() => Promise<PresenceOverviewDto>>(),
  handlers: null as EventHandlers | null,
}));

vi.mock("@/api/appJobs", () => ({
  canStreamEvents: true,
  jobsApi: { jobs: api.jobs, presence: api.presence },
  streamAppEvents: (handlers: EventHandlers) => ((api.handlers = handlers), () => undefined),
}));

const entry = (appId: string, presence: AppPresenceDto["presence"], progress: number | null = null): AppPresenceDto => ({
  appId, appName: appId, appIcon: null, presence, ghost: presence === "installing", progress, jobId: null, jobKind: null, jobPhase: null,
});
const overview = (...apps: AppPresenceDto[]): PresenceOverviewDto => ({ dockerAvailable: true, apps });
const flush = () => new Promise((r) => setTimeout(r, 0));

async function load() {
  vi.resetModules();
  return import("./presenceStore");
}

beforeEach(() => {
  api.handlers = null;
  api.jobs.mockReset().mockResolvedValue([]);
  api.presence.mockReset();
});

describe("presence store", () => {
  it("loads, then follows live events", async () => {
    const store = await load();
    api.presence.mockResolvedValue(overview(entry("a", "running")));
    const off = store.subscribe(() => {});
    await flush();
    expect(store.snapshot()).toMatchObject({ loaded: true, apps: [{ appId: "a", presence: "running" }] });
    api.handlers?.onPresence({ appId: "b", entry: entry("b", "installing", 0.3) });
    expect(store.snapshot().apps.map((a) => a.appId)).toEqual(["a", "b"]);
    api.handlers?.onPresence({ appId: "b", entry: null });
    expect(store.snapshot().apps.map((a) => a.appId)).toEqual(["a"]);
    off();
  });

  it("keeps a live event newer than a late answer, and reloads when apps change", async () => {
    const store = await load();
    let resolve: (o: PresenceOverviewDto) => void = () => {};
    api.presence.mockReturnValueOnce(new Promise((r) => (resolve = r)));
    const off = store.subscribe(() => {});
    api.handlers?.onPresence({ appId: "a", entry: entry("a", "updating", 0.5) });
    resolve(overview(entry("a", "running")));
    await flush();
    expect(store.snapshot().apps[0]?.presence).toBe("updating");

    api.presence.mockResolvedValue(overview(entry("a", "stopped")));
    api.handlers?.onApp({ appId: "a", action: "die" });
    await flush();
    expect(api.presence).toHaveBeenCalledTimes(2);
    expect(store.snapshot().apps[0]?.presence).toBe("stopped");
    off();
  });
});
