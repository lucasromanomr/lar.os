// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JobLogLineDto } from "@/api/appJobs";
import { t } from "@/i18n";
import { JobLogView } from "./JobLogView";
import { queuedJob } from "./queued";
import type { JobLogState } from "./useJobLog";

const line = (seq: number, level: JobLogLineDto["level"], text: string): JobLogLineDto => ({ seq, at: "2026-12-10T10:00:00Z", level, text });

const state = (over: Partial<JobLogState>): JobLogState => ({ lines: [], job: null, ended: false, failed: false, ...over });

afterEach(cleanup);

describe("JobLogView", () => {
  it("shows the lines with their level and the live state", () => {
    render(<JobLogView log={state({ lines: [line(1, "info", "started"), line(2, "error", "boom")] })} />);
    expect(screen.getByRole("status").textContent).toContain(t("joblog.live"));
    const boom = screen.getByText("boom").parentElement;
    expect(boom?.dataset.level).toBe("error");
    expect(screen.getByText("started").parentElement?.dataset.level).toBe("info");
  });

  it("waits for the first line and reports an unreadable log", () => {
    const { rerender } = render(<JobLogView log={state({})} />);
    expect(screen.getByText(t("joblog.waiting"))).toBeTruthy();
    expect(screen.getByRole("button", { name: t("joblog.copy") }).hasAttribute("disabled")).toBe(true);
    rerender(<JobLogView log={state({ failed: true })} />);
    expect(screen.getAllByText(t("joblog.unreadable")).length).toBe(2);
  });

  it("says done when the job ended", () => {
    render(<JobLogView log={state({ ended: true, lines: [line(1, "info", "Done")] })} />);
    expect(screen.getByRole("status").textContent).toContain(t("joblog.done"));
  });

  it("announces a translated reason when an image prevents an install", () => {
    const params = { image: "example/worker:1", platform: "linux/arm64" };
    const job = {
      ...queuedJob({ appId: "web", jobId: 1 }, "install"),
      phase: "failed" as const,
      errorCode: "app_image_platform_unsupported",
      errorParams: params,
    };
    render(<JobLogView log={state({ job, ended: true })} />);
    expect(screen.getByRole("status").textContent).toBe(t("errors.appImagePlatformUnsupported", params));
  });

  it("copies the whole log", async () => {
    const writeText = vi.fn((_text: string) => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    render(<JobLogView log={state({ lines: [line(1, "info", "a"), line(2, "warn", "b")] })} />);
    fireEvent.click(screen.getByRole("button", { name: t("joblog.copy") }));
    await waitFor(() => expect(screen.getByRole("button", { name: t("joblog.copied") })).toBeTruthy());
    expect(writeText).toHaveBeenCalledOnce();
    expect(writeText.mock.calls[0]?.[0]).toContain("b");
  });
});
