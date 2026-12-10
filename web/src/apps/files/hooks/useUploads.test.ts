// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { type UploadOptions, uploadFile } from "@/api/files";
import { useUploads } from "./useUploads";

vi.mock("@/api/files", () => ({ uploadFile: vi.fn() }));

type Pending = { name: string; options: UploadOptions; resolve: () => void; reject: (e: unknown) => void };
let pending: Pending[] = [];

beforeEach(() => {
  pending = [];
  vi.mocked(uploadFile).mockImplementation(
    (_dir, file, options = {}) =>
      new Promise((resolve, reject) => {
        const entry = { name: file.name, path: file.name, kind: "file", sizeBytes: file.size, modified: "" };
        pending.push({ name: file.name, options, resolve: () => resolve(entry as never), reject });
        options.signal?.addEventListener("abort", () => reject(new ApiError(0, "aborted", "cancelled")));
      }),
  );
});
afterEach(() => {
  vi.useRealTimers();
  vi.clearAllMocks();
});

const file = (name: string) => new File(["hello"], name);
const statuses = (tasks: { status: string }[]) => tasks.map((t) => t.status);

describe("useUploads", () => {
  it("sends files one at a time, in order, and reports each folder", async () => {
    const onUploaded = vi.fn();
    const { result } = renderHook(() => useUploads(onUploaded));
    act(() => result.current.add([file("a.txt"), file("b.txt")], "Docs"));
    await waitFor(() => expect(pending).toHaveLength(1));
    expect(statuses(result.current.tasks)).toEqual(["uploading", "queued"]);
    act(() => pending[0]?.options.onProgress?.(3));
    expect(result.current.tasks[0]?.sentBytes).toBe(3);
    await act(async () => pending[0]?.resolve());
    await waitFor(() => expect(pending).toHaveLength(2));
    expect(onUploaded).toHaveBeenCalledWith("Docs");
    expect(vi.mocked(uploadFile).mock.calls[1]?.[1].name).toBe("b.txt");
  });

  it("waits for a decision on a name clash and retries with overwrite", async () => {
    const { result } = renderHook(() => useUploads(vi.fn()));
    act(() => result.current.add([file("a.txt")], ""));
    await waitFor(() => expect(pending).toHaveLength(1));
    await act(async () => pending[0]?.reject(new ApiError(409, "conflict", "exists")));
    expect(statuses(result.current.tasks)).toEqual(["conflict"]);
    act(() => result.current.resolve(1, true));
    await waitFor(() => expect(pending).toHaveLength(2));
    expect(pending[1]?.options.overwrite).toBe(true);
  });

  it("marks other errors as failed and keeps going", async () => {
    const { result } = renderHook(() => useUploads(vi.fn()));
    act(() => result.current.add([file("a.txt"), file("b.txt")], ""));
    await waitFor(() => expect(pending).toHaveLength(1));
    await act(async () => pending[0]?.reject(new ApiError(507, "http_507", "full")));
    await waitFor(() => expect(pending).toHaveLength(2));
    expect(statuses(result.current.tasks)).toEqual(["failed", "uploading"]);
  });

  it("cancelling aborts the request in flight", async () => {
    const { result } = renderHook(() => useUploads(vi.fn()));
    act(() => result.current.add([file("a.txt")], ""));
    await waitFor(() => expect(pending).toHaveLength(1));
    await act(async () => result.current.cancel(1));
    expect(pending[0]?.options.signal?.aborted).toBe(true);
    expect(statuses(result.current.tasks)).toEqual(["cancelled"]);
  });

  it("closing the app cancels what is still being sent", async () => {
    const { result, unmount } = renderHook(() => useUploads(vi.fn()));
    act(() => result.current.add([file("a.txt")], ""));
    await waitFor(() => expect(pending).toHaveLength(1));
    unmount();
    expect(pending[0]?.options.signal?.aborted).toBe(true);
  });

  it("tidies a finished batch away after a moment, but not one with problems", async () => {
    const { result } = renderHook(() => useUploads(vi.fn()));
    act(() => result.current.add([file("a.txt")], ""));
    await waitFor(() => expect(pending).toHaveLength(1));
    vi.useFakeTimers();
    await act(async () => pending[0]?.resolve());
    expect(statuses(result.current.tasks)).toEqual(["done"]);
    act(() => void vi.advanceTimersByTime(5000));
    expect(result.current.tasks).toEqual([]);

    vi.useRealTimers();
    act(() => result.current.add([file("b.txt")], ""));
    await waitFor(() => expect(pending).toHaveLength(2));
    vi.useFakeTimers();
    await act(async () => pending[1]?.reject(new ApiError(500, "internal", "boom")));
    act(() => void vi.advanceTimersByTime(10_000));
    expect(statuses(result.current.tasks)).toEqual(["failed"]);
  });

  it("ignores an empty drop", () => {
    const { result } = renderHook(() => useUploads(vi.fn()));
    act(() => result.current.add([], "Docs"));
    expect(result.current.tasks).toEqual([]);
  });
});
