import { describe, expect, it } from "vitest";
import type { JobDto } from "@/api/appJobs";
import { activeJob, anyActive, applyJob, fromList, percent } from "./jobs";

const job = (id: number, appId: string, phase: JobDto["phase"], progress = 0): JobDto => ({
  id,
  appId,
  appName: appId,
  appIcon: null,
  kind: "install",
  phase,
  progress,
  bytesDone: 0,
  bytesTotal: 0,
  message: "",
  error: null, errorCode: null, errorParams: {},
});

describe("app jobs", () => {
  it("keeps the newest job of each app", () => {
    let jobs = applyJob(new Map(), job(2, "a", "pulling"));
    jobs = applyJob(jobs, job(1, "a", "done"));
    expect(jobs.get("a")?.id).toBe(2);
    jobs = applyJob(jobs, job(3, "a", "starting"));
    expect(jobs.get("a")?.phase).toBe("starting");
  });

  it("builds the map from a list", () => {
    const jobs = fromList([job(1, "a", "done"), job(4, "b", "pulling"), job(2, "a", "failed")]);
    expect(jobs.get("a")?.id).toBe(2);
    expect(jobs.size).toBe(2);
  });

  it("treats done and failed as finished", () => {
    const jobs = fromList([job(1, "a", "done"), job(2, "b", "pulling")]);
    expect(activeJob(jobs, "a")).toBeUndefined();
    expect(activeJob(jobs, "b")?.id).toBe(2);
    expect(anyActive(jobs)).toBe(true);
    expect(anyActive(fromList([job(1, "a", "failed")]))).toBe(false);
  });

  it("clamps progress to a percentage", () => {
    expect(percent(job(1, "a", "pulling", 0.456))).toBe(46);
    expect(percent(job(1, "a", "pulling", 2))).toBe(100);
    expect(percent(job(1, "a", "pulling", -1))).toBe(0);
  });
});
