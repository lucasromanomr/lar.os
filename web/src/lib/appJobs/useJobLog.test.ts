// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { JobDto, JobLogDto, JobLogHandlers, JobLogLineDto } from "@/api/appJobs";

const api = vi.hoisted(() => ({
  stream: false,
  jobLog: vi.fn<(id: number) => Promise<JobLogDto>>(),
  handlers: null as JobLogHandlers | null,
  close: vi.fn(),
}));

vi.mock("@/api/appJobs", () => ({
  get canStreamEvents() {
    return api.stream;
  },
  jobsApi: { jobLog: api.jobLog },
  streamJobLog: (_: number, handlers: JobLogHandlers) => ((api.handlers = handlers), api.close),
}));

const { useJobLog } = await import("./useJobLog");

const line = (seq: number): JobLogLineDto => ({ seq, at: "2026-12-10T10:00:00Z", level: "info", text: `line ${seq}` });
const job = (phase: JobDto["phase"]): JobDto => ({
  id: 4, appId: "web", appName: "Web", appIcon: null, kind: "install", phase, progress: 0, bytesDone: 0, bytesTotal: 0, message: "", error: null, errorCode: null, errorParams: {},
});

beforeEach(() => {
  api.jobLog.mockReset();
  api.handlers = null;
  api.close.mockReset();
});

describe("useJobLog", () => {
  it("polls in mock mode until the job ends", async () => {
    api.stream = false;
    api.jobLog.mockResolvedValueOnce({ job: job("pulling"), lines: [line(1)] }).mockResolvedValue({ job: job("done"), lines: [line(1), line(2)] });
    const { result } = renderHook(() => useJobLog(4));
    await waitFor(() => expect(result.current.lines).toHaveLength(1));
    await waitFor(() => expect(result.current.ended).toBe(true), { timeout: 2_000 });
    expect(result.current.lines.map((l) => l.seq)).toEqual([1, 2]);
    expect(api.jobLog).toHaveBeenCalledTimes(2);
  });

  it("streams lines, ends on done and closes when unmounted", () => {
    api.stream = true;
    const { result, unmount } = renderHook(() => useJobLog(4));
    act(() => {
      api.handlers?.onLine(line(1));
      api.handlers?.onLine(line(1));
      api.handlers?.onLine(line(2));
    });
    expect(result.current.lines.map((l) => l.seq)).toEqual([1, 2]);
    act(() => api.handlers?.onDone(job("failed")));
    expect(result.current).toMatchObject({ ended: true, job: { phase: "failed" } });
    unmount();
    expect(api.close).toHaveBeenCalled();
  });

  it("follows nothing without a job", () => {
    const { result } = renderHook(() => useJobLog(null));
    expect(result.current.lines).toEqual([]);
    expect(api.jobLog).not.toHaveBeenCalled();
  });
});
