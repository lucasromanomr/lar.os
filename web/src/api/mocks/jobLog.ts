// A made-up job log for the mock backend: lines appear as the fake job's clock moves, so the
// live "Install log" can be seen without a server.
import type { JobDto } from "../generated/JobDto";
import type { JobLogLineDto } from "../generated/JobLogLineDto";

type Step = [at: number, level: JobLogLineDto["level"], text: string];

function installSteps(id: string, name: string, kind: string): Step[] {
  const image = `example/${id}:1.4.2`;
  const redis = "public.ecr.aws/docker/library/redis:7-alpine";
  const container = (service: string, what: string): Step => [0, "info", `Container lar-${id}-${service}-1 ${what}`];
  const timed = (steps: Step[], from: number, to: number): Step[] => steps.map(([, level, text], i) => [from + ((to - from) * i) / steps.length, level, text]);
  return [
    [0, "info", `${kind === "install" ? "Install" : "Update"} of ${name} started`],
    [0.02, "info", `downloading ${image} (1 of 2)`],
    [0.16, "info", `${image}: 25% of 142.6 MB`],
    [0.3, "info", `${image}: 50% of 142.6 MB`],
    [0.44, "info", `${image}: 75% of 142.6 MB`],
    [0.55, "info", `Pulled ${image} (142.6 MB)`],
    [0.57, "info", `downloading ${redis} (2 of 2)`],
    [0.68, "info", `Pulled ${redis} (17.3 MB)`],
    [0.7, "info", "starting containers"],
    ...timed([[0, "info", `Network lar-${id}_default Creating`], [0, "info", `Network lar-${id}_default Created`], container("redis", "Creating"), container("redis", "Created"), container(id, "Creating"), container(id, "Created"), container("redis", "Starting"), container("redis", "Started"), container(id, "Starting"), container(id, "Started"), container(id, "Waiting")], 0.72, 0.9),
    [0.93, "warn", `Container lar-${id}-${id}-1 health check took 4.2 s, retrying`],
    [0.98, "info", `Container lar-${id}-${id}-1 Healthy`],
  ];
}

function removeSteps(name: string): Step[] {
  return [
    [0, "info", `Removal of ${name} started`],
    [0.05, "info", "stopping containers"],
    [0.4, "info", "Container stopped"],
    [0.7, "info", "deleting files"],
  ];
}

/** The lines job `job` wrote by `progress` (0 to 1), and "Done" once it ended. */
export function mockJobLog(job: JobDto, startedAt: number, progress: number): JobLogLineDto[] {
  const steps = job.kind === "remove" ? removeSteps(job.appName) : installSteps(job.appId, job.appName, job.kind);
  const done: Step[] = progress >= 1 ? [[1, "info", "Done"]] : [];
  const runMs = 15_000;
  return [...steps.filter(([at]) => at <= progress), ...done].map(([at, level, text], i) => ({
    seq: i + 1,
    at: new Date(startedAt + at * runMs).toISOString(),
    level,
    text,
  }));
}
