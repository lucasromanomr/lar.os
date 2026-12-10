import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { uploadsApi } from "@/api/uploads";
import { PART_BYTES, uploadResumable } from "./resumableUpload";

const entry = { name: "big.bin", path: "big.bin", kind: "file" as const, sizeBytes: 0, modified: "" };

/** A server that keeps bytes, drops the connection on the chosen calls and keeps part of that part. */
function fakeServer(size: number, dropOnCalls: number[]) {
  let received = 0;
  let calls = 0;
  const api = {
    start: vi.fn(async () => ({ id: "u1", size, received: 0 })),
    status: vi.fn(async () => ({ id: "u1", size, received })),
    cancel: vi.fn(async () => undefined),
    sendPart: vi.fn(async (_id: string, offset: number, part: Blob) => {
      calls += 1;
      if (offset !== received) throw new ApiError(409, "upload_offset", "wrong");
      if (dropOnCalls.includes(calls)) {
        received += Math.floor(part.size / 2);
        throw new ApiError(0, "network", "reset");
      }
      received += part.size;
      return { received, entry: received === size ? entry : null };
    }),
  };
  return api as typeof api & typeof uploadsApi;
}

afterEach(() => vi.useRealTimers());

describe("uploadResumable", () => {
  it("resumes from what the server kept after a dropped connection", async () => {
    vi.useFakeTimers();
    const size = PART_BYTES * 2 + 10;
    const api = fakeServer(size, [2]);
    const onRetry = vi.fn();
    const done = uploadResumable("", new File([new Uint8Array(size)], "big.bin"), { onRetry }, api);
    await vi.runAllTimersAsync();
    await expect(done).resolves.toBe(entry);
    expect(onRetry).toHaveBeenCalledWith(1);
    expect(api.status).toHaveBeenCalledTimes(1);
    const offsets = api.sendPart.mock.calls.map((call) => call[1]);
    expect(offsets).toEqual([0, PART_BYTES, PART_BYTES + PART_BYTES / 2, PART_BYTES * 2 + PART_BYTES / 2].filter((o) => o < size));
    expect(api.cancel).not.toHaveBeenCalled();
  });

  it("gives up on errors that waiting cannot fix, and frees the space", async () => {
    const api = fakeServer(10, []);
    api.sendPart.mockRejectedValueOnce(new ApiError(409, "conflict", "exists"));
    await expect(uploadResumable("", new File(["0123456789"], "a"), {}, api)).rejects.toMatchObject({ code: "conflict" });
    expect(api.cancel).toHaveBeenCalledWith("u1");
  });
});
