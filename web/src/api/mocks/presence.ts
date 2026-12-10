// App presence for the mock backend, worked out from the fake apps and jobs like the server does.
import type { AppDto } from "../generated/AppDto";
import type { AppPresenceDto } from "../generated/AppPresenceDto";
import type { AppsOverviewDto } from "../generated/AppsOverviewDto";
import type { JobDto } from "../generated/JobDto";
import type { PresenceDto } from "../generated/PresenceDto";

const finished = (job: JobDto) => job.phase === "done" || job.phase === "failed";

function ofJob(job: JobDto): PresenceDto {
  if (job.kind === "install") return "installing";
  if (job.kind === "remove") return "removing";
  if (job.kind === "reconfigure") return "reconfiguring";
  return "updating";
}

function ofStatus(status: AppDto["status"]): PresenceDto {
  return status === "missing" ? "error" : status;
}

/** The newest running job of `appId`. */
function running(jobs: readonly JobDto[], appId: string): JobDto | undefined {
  return jobs.filter((j) => j.appId === appId && !finished(j)).at(-1);
}

/** `app` with its presence and progress filled in. */
export function withPresence<T extends Omit<AppDto, "presence" | "progress">>(app: T, jobs: readonly JobDto[]): T & Pick<AppDto, "presence" | "progress"> {
  const job = running(jobs, app.id);
  return { ...app, presence: job ? ofJob(job) : ofStatus(app.status), progress: job?.progress ?? null };
}

function entry(appId: string, name: string, icon: string | null, presence: PresenceDto, job: JobDto | undefined): AppPresenceDto {
  return { appId, appName: name, appIcon: icon, presence, ghost: presence === "installing", progress: job?.progress ?? null, jobId: job?.id ?? null, jobKind: job?.kind ?? null, jobPhase: job?.phase ?? null };
}

/** Installed apps, then ghosts of apps being installed. */
export function presenceOverview(overview: AppsOverviewDto, jobs: readonly JobDto[]) {
  const apps = overview.apps.map((a) => entry(a.id, a.name, a.icon, a.presence, running(jobs, a.id)));
  const ghosts = jobs
    .filter((j) => j.kind === "install" && !finished(j) && !overview.apps.some((a) => a.id === j.appId))
    .map((j) => entry(j.appId, j.appName, j.appIcon, "installing", j));
  return { dockerAvailable: overview.dockerAvailable, apps: [...apps, ...ghosts] };
}
