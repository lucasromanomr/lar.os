// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type ImportJob, importsApi, streamImport } from "@/api/imports";
import { useImports } from "./useImports";

type Stream = { id: number; onJob: (job: ImportJob) => void; onEnd: () => void; closed: boolean };
let streams: Stream[] = [];

vi.mock("@/api/imports", () => ({
  canStreamImports: true,
  importsApi: { list: vi.fn(), create: vi.fn(), cancel: vi.fn() },
  streamImport: vi.fn(),
}));

const job = (id: number, status: ImportJob["status"], destination = "Photos") => ({ id, status, destination }) as ImportJob;

beforeEach(() => {
  streams = [];
  vi.mocked(streamImport).mockImplementation((id, onJob, onEnd) => {
    const stream = { id, onJob, onEnd, closed: false };
    streams.push(stream);
    return () => void (stream.closed = true);
  });
  vi.mocked(importsApi.list).mockResolvedValue([job(1, "running"), job(2, "done")]);
  vi.mocked(importsApi.cancel).mockResolvedValue(undefined);
});
afterEach(() => {
  vi.clearAllMocks();
  vi.useRealTimers();
});

describe("useImports", () => {
  it("shows the jobs still open and follows each one live", async () => {
    const { result } = renderHook(() => useImports(vi.fn()));
    await waitFor(() => expect(result.current.jobs.map((j) => j.id)).toEqual([1]));
    expect(streams.map((s) => s.id)).toEqual([1]);
  });

  it("reports a finished job once and stops following it", async () => {
    const onFinished = vi.fn();
    renderHook(() => useImports(onFinished));
    await waitFor(() => expect(streams).toHaveLength(1));
    act(() => streams[0]?.onJob(job(1, "done", "Photos/2026")));
    act(() => streams[0]?.onEnd());
    expect(onFinished).toHaveBeenCalledExactlyOnceWith("Photos/2026");
    expect(streams[0]?.closed).toBe(true);
  });

  it("reads a job again after a pause when its stream breaks", async () => {
    vi.useFakeTimers();
    const onFinished = vi.fn();
    renderHook(() => useImports(onFinished));
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(streams).toHaveLength(1);
    vi.mocked(importsApi.list).mockResolvedValue([job(1, "failed", "Photos")]);
    act(() => streams[0]?.onEnd());
    await act(() => vi.advanceTimersByTimeAsync(1999));
    expect(importsApi.list).toHaveBeenCalledOnce();
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(importsApi.list).toHaveBeenCalledTimes(2);
    expect(onFinished).toHaveBeenCalledWith("Photos");
  });

  it("starts a job, follows it, and clears finished ones from the panel", async () => {
    vi.mocked(importsApi.list).mockResolvedValue([]);
    vi.mocked(importsApi.create).mockResolvedValue(job(5, "queued"));
    const { result } = renderHook(() => useImports(vi.fn()));
    await act(() => result.current.start({} as never));
    expect(streams.map((s) => s.id)).toEqual([5]);
    act(() => streams[0]?.onJob(job(5, "done")));
    expect(result.current.jobs).toHaveLength(1);
    act(() => result.current.clear());
    expect(result.current.jobs).toEqual([]);
  });

  it("closes every stream when the app closes", async () => {
    const { unmount } = renderHook(() => useImports(vi.fn()));
    await waitFor(() => expect(streams).toHaveLength(1));
    unmount();
    expect(streams[0]?.closed).toBe(true);
  });
});
