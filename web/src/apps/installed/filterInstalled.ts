import type { AppDto, AppsOverviewDto } from "@/api/apps";
import { activeJob, pendingInstalls, type JobsByApp } from "@/lib/appJobs/jobs";

export const states = ["all", "running", "stopped", "attention", "busy", "updates"] as const;
export type AppFilter = { query: string; state: typeof states[number] };
export const initialFilter: AppFilter = { query: "", state: "all" };
export type AppResults = ReturnType<typeof filterInstalled>;

function fold(value: string) {
  return value.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim();
}

function stateOf(app: AppDto, jobs: JobsByApp) {
  if (activeJob(jobs, app.id)) return "busy";
  switch (app.presence) {
    case "running":
    case "stopped":
      return app.presence;
    case "installing":
    case "updating":
    case "removing":
    case "preparing":
    case "reconfiguring":
      return "busy";
    default:
      return "attention";
  }
}

/** Filter the current snapshot without changing selection or treating hidden apps as pending installs. */
export function filterInstalled(
  data: AppsOverviewDto,
  { jobs, updates }: { jobs: JobsByApp; updates: readonly { appId: string }[] },
  filter: AppFilter,
) {
  const query = fold(filter.query);
  const { state } = filter;
  const matches = (name: string, id: string) => !query || fold(name).includes(query) || fold(id).includes(query);
  const installs = pendingInstalls(jobs, data.apps);
  const newer = state === "updates" ? new Set(updates.map((u) => u.appId)) : null;
  const apps = data.apps.filter((app) =>
    matches(app.name, app.id) && (state === "all" || (newer ? newer.has(app.id) : stateOf(app, jobs) === state)),
  );
  const pending = state === "all" || state === "busy" ? installs.filter((job) => matches(job.appName, job.appId)) : [];
  return { apps, pending, total: data.apps.length + installs.length, otherCount: data.otherContainers.length };
}
