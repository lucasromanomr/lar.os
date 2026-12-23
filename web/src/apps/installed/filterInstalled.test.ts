import { describe, expect, it } from "vitest";
import type { JobDto } from "@/api/appJobs";
import type { AppDto, AppsOverviewDto } from "@/api/apps";
import { filterInstalled, initialFilter } from "./filterInstalled";

const app: AppDto = {
  id: "photos", name: "Álbum", icon: null, customName: true, customIcon: false, openInWindow: false,
  webPort: 8080, publicHost: null, webPath: "/", webScheme: "https", source: { kind: "custom" }, version: "1.2",
  installedAt: "2026-12-01T00:00:00Z", status: "running", presence: "running", progress: null, containers: [],
};
const overview: AppsOverviewDto = {
  apps: [app, { ...app, id: "reader", name: "Books", presence: "stopped", status: "stopped" }],
  otherContainers: [{ id: "db", name: "Database", image: "db", state: "running", status: "", ports: [], project: null, service: null }],
  dockerAvailable: true,
};
const job: JobDto = {
  id: 1, appId: "music", appName: "Música", appIcon: null, kind: "install", phase: "pulling",
  progress: 0.3, bytesDone: 3, bytesTotal: 10, message: "", error: null, errorCode: null, errorParams: {},
};
const menu = { jobs: new Map([[job.appId, job]]), updates: [{ appId: "reader" }] };

describe("Installed app filters", () => {
  it("combines name or ID search with state while keeping other containers separate", () => {
    const all = filterInstalled(overview, menu, initialFilter);
    expect(all).toEqual({ apps: overview.apps, pending: [job], total: 3, otherCount: 1 });
    expect(filterInstalled(overview, menu, { query: " ALBUm ", state: "running" }).apps).toEqual([app]);
    expect(filterInstalled(overview, menu, { query: "photo", state: "running" }).apps).toEqual([app]);
    expect(filterInstalled(overview, menu, { query: "Álb", state: "stopped" })).toEqual({
      apps: [], pending: [], total: 3, otherCount: 1,
    });
    expect(filterInstalled(overview, menu, { query: "", state: "updates" }).apps.map((a) => a.id)).toEqual(["reader"]);
  });

  it("keeps installations in progress exactly once as the app joins the live inventory", () => {
    const busy = { query: "musica", state: "busy" } as const;
    expect(filterInstalled(overview, menu, busy).pending).toEqual([job]);
    const music = { ...app, name: job.appName, id: job.appId };
    const data = { ...overview, apps: [music] };
    expect(filterInstalled(data, menu, busy)).toMatchObject({ apps: [music], pending: [], total: 1 });
    expect(filterInstalled(data, menu, { query: "", state: "running" }).apps).toEqual([]);
    const done = { ...menu, jobs: new Map([[job.appId, { ...job, phase: "done" as const }]]) };
    expect(filterInstalled(data, done, busy)).toMatchObject({ apps: [], pending: [] });
    expect(filterInstalled(data, done, { query: "", state: "running" }).apps).toEqual([music]);
  });

  it("distinguishes problems from work in progress and intentionally stopped apps", () => {
    const presence = ["unavailable", "error", "unknown", "partial", "restarting", "preparing", "updating", "stopped"] as const;
    const data = { ...overview, apps: presence.map((value) => ({ ...app, id: value, presence: value })) };
    const shown = (state: "attention" | "busy" | "stopped") => filterInstalled(data, menu, { state, query: "" }).apps.map((a) => a.presence);
    expect(shown("attention")).toEqual(["unavailable", "error", "unknown", "partial", "restarting"]);
    expect(shown("busy")).toEqual(["preparing", "updating"]);
    expect(shown("stopped")).toEqual(["stopped"]);
  });
});
