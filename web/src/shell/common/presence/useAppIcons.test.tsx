// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AppPresenceDto } from "@/api/appJobs";
import type { AppDto, AppsOverviewDto } from "@/api/apps";
import { useAppsOverview, useAppUpdates } from "@/lib/appJobs/useAppsOverview";
import { AppIconsProvider, useAppIcons } from "./useAppIcons";

const source = vi.hoisted(() => ({
  overview: vi.fn<(signal?: AbortSignal) => Promise<AppsOverviewDto>>(),
  updates: vi.fn(),
  version: 0,
  jobs: new Map(),
  presence: [] as AppPresenceDto[],
}));

vi.mock("@/api/appJobs", () => ({ jobsApi: { updates: source.updates } }));
vi.mock("@/api/apps", () => ({ appsApi: { overview: source.overview } }));
vi.mock("@/lib/appJobs/useAppEvents", () => ({ useAppEvents: () => ({ appsVersion: source.version, jobs: source.jobs }) }));
vi.mock("@/lib/appJobs/usePresence", () => ({ usePresence: () => ({ apps: source.presence }) }));

function overview(name: string): AppsOverviewDto {
  const app: AppDto = {
    id: "notes", name, icon: null, customName: false, customIcon: false, openInWindow: false, webPort: null, publicHost: null, webPath: "/",
    webScheme: "http", source: { kind: "custom" }, version: null, installedAt: "2026-01-01T00:00:00Z",
    status: "running", presence: "running", progress: null, containers: [],
  };
  return { dockerAvailable: true, apps: [app], otherContainers: [] };
}

const session = () => renderHook(() => ({ first: useAppIcons(), second: useAppIcons() }), { wrapper: AppIconsProvider });

beforeEach(() => {
  source.overview.mockReset();
  source.updates.mockReset().mockResolvedValue([]);
  source.version = 0;
  source.presence = [];
});

describe("installed app icons", () => {
  it("shares one response and refreshes it on app events", async () => {
    source.overview.mockResolvedValueOnce(overview("Notes")).mockResolvedValueOnce(overview("Renamed"));
    const view = session();
    await waitFor(() => expect(view.result.current.first?.[0]?.app?.name).toBe("Notes"));
    expect(view.result.current.first).toBe(view.result.current.second);
    expect(source.overview).toHaveBeenCalledTimes(1);

    source.presence = [{
      appId: "pending", appName: "Installing", appIcon: null, presence: "installing", ghost: true,
      progress: 0.5, jobId: null, jobKind: null, jobPhase: null,
    }];
    view.rerender();
    expect(view.result.current.second?.map(({ appId }) => appId)).toEqual(["notes", "pending"]);
    expect(source.overview).toHaveBeenCalledTimes(1);

    source.version += 1;
    view.rerender();
    await waitFor(() => expect(view.result.current.second?.[0]?.app?.name).toBe("Renamed"));
    expect(source.overview).toHaveBeenCalledTimes(2);
  });

  it("shares reads between open Store and Apps windows without polling updates at sign-in", async () => {
    source.overview.mockResolvedValue(overview("Notes"));
    const shell = session();
    await waitFor(() => expect(shell.result.current.first).toHaveLength(1));
    expect(source.updates).not.toHaveBeenCalled();
    shell.unmount();
    source.overview.mockClear();

    const view = renderHook(() => ({
      overview: useAppsOverview(), apps: useAppUpdates(), store: useAppUpdates(),
    }), { wrapper: AppIconsProvider });
    await waitFor(() => expect(view.result.current.overview.data?.apps).toHaveLength(1));
    expect(view.result.current.store.data).toBe(view.result.current.apps.data);
    source.version += 1;
    view.rerender();
    await waitFor(() => expect(view.result.current.store.loading).toBe(false));
    expect(source.updates).toHaveBeenCalledTimes(2);
    expect(source.overview).toHaveBeenCalledTimes(2);
  });

  it("keeps the last list when a refresh fails and drops it when the session ends", async () => {
    let complete: (answer: AppsOverviewDto) => void = () => {};
    const late = new Promise<AppsOverviewDto>((resolve) => { complete = resolve; });
    source.overview.mockResolvedValueOnce(overview("Previous session")).mockRejectedValueOnce(new Error("Offline"))
      .mockReturnValueOnce(late).mockResolvedValueOnce(overview("New session"));

    const previous = session();
    await waitFor(() => expect(previous.result.current.first?.[0]?.app?.name).toBe("Previous session"));
    source.version += 1;
    previous.rerender();
    await waitFor(() => expect(source.overview).toHaveBeenCalledTimes(2));
    expect(previous.result.current.first?.[0]?.app?.name).toBe("Previous session");

    source.version += 1;
    previous.rerender();
    const signal = source.overview.mock.calls[2]?.[0];
    previous.unmount();
    expect(signal?.aborted).toBe(true);
    const next = session();
    expect(next.result.current.first).toBeNull();
    await waitFor(() => expect(next.result.current.first?.[0]?.app?.name).toBe("New session"));
    await act(async () => complete(overview("Outdated")));
    expect(next.result.current.second?.[0]?.app?.name).toBe("New session");
  });
});
