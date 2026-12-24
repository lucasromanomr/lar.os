// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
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

it.each(["available", "disabled", "manual"] as const)("shows the public link in a completed install only when %s", async (state) => {
  const { appAddressesApi } = await import("@/api/remoteAccess");
  const { fixture } = await import("@/apps/settings/remote/appAddresses/testAddressFixture");
  const read = vi.spyOn(appAddressesApi, "read").mockResolvedValue({
    enabled: state !== "disabled", autoNewApps: state !== "manual", chosen: "home.example.com", zone: "example.com", choices: [], addresses: [],
    apps: [state === "manual" ? { ...fixture, state: "off", reason: "disabled", hostname: null }
      : { ...fixture, hostname: "tv.example.com" }], handMadeKnown: true,
  });
  try {
    jobs.set("notes", { ...queuedJob({ jobId: 5, appId: "notes" }, "install"), phase: "done" });
    render(<JobLogSheet jobId={5} appName="Notes" open onOpenChange={vi.fn()} />);
    await waitFor(() => expect(read).toHaveBeenCalledOnce());
    const query = { name: t("appAddresses.rows.open") };
    const link = state === "available" ? await screen.findByRole("link", query) : screen.queryByRole("link", query);
    expect(link?.getAttribute("href") ?? null).toBe(state === "available" ? "https://tv.example.com" : null);
    const address = link?.previousElementSibling;
    expect(address?.textContent ?? null).toBe(state === "available" ? "tv.example.com" : null);
    expect(address?.querySelectorAll("wbr").length ?? 0).toBe(state === "available" ? 2 : 0);
  } finally {
    read.mockRestore();
  }
});
