// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JobDto } from "@/api/appJobs";
import { t } from "@/i18n";
import { JobLogSheet } from "./JobLogSheet";
import { queuedJob } from "./queued";

const jobs = vi.hoisted(() => new Map<string, JobDto>());
vi.mock("./useAppEvents", () => ({ useAppEvents: () => ({ jobs }) }));
vi.mock("./useJobLog", () => ({ useJobLog: () => ({ lines: [], ended: false, failed: false }) }));
afterEach(() => { cleanup(); jobs.clear(); });

describe("job log sheet", () => {
  it("closes the sheet without dropping the job, and offers normal close after completion", () => {
    const job = queuedJob({ jobId: 5, appId: "notes" }, "update");
    jobs.set("notes", job);
    const close = vi.fn();
    const sheet = <JobLogSheet jobId={5} appName="Notes" open onOpenChange={close} />;
    const view = render(sheet);
    fireEvent.click(screen.getByRole("button", { name: t("joblog.background") }));
    expect(close).toHaveBeenCalledWith(false);
    expect(jobs.get("notes")).toBe(job);
    jobs.set("notes", { ...job, phase: "done" });
    view.rerender(<JobLogSheet jobId={5} appName="Notes" open onOpenChange={close} />);
    expect(screen.queryByRole("button", { name: t("joblog.background") })).toBeNull();
    expect(screen.getAllByRole("button", { name: t("common.close") })).toHaveLength(2);
  });
});
