import { describe, expect, it } from "vitest";
import { batchPercent, nextUpload, uploadsReducer, type UploadTask } from "./uploads";

const file = (name: string, size: number) => new File([new Uint8Array(size)], name);

describe("uploads", () => {
  const added = uploadsReducer([], { type: "add", files: [file("a", 10), file("b", 30)], dir: "x", firstId: 1 });

  it("queues files and sends one at a time", () => {
    expect(added.map((t) => t.status)).toEqual(["queued", "queued"]);
    expect(nextUpload(added)?.id).toBe(1);
    const started = uploadsReducer(added, { type: "start", id: 1 });
    expect(nextUpload(started)).toBeUndefined();
    const done = uploadsReducer(uploadsReducer(started, { type: "progress", id: 1, sentBytes: 4 }), { type: "done", id: 1 });
    expect(done[0]?.sentBytes).toBe(10);
    expect(nextUpload(done)?.id).toBe(2);
  });

  it("asks on conflict and retries with overwrite", () => {
    let tasks: UploadTask[] = uploadsReducer(added, { type: "conflict", id: 1 });
    expect(nextUpload(tasks)?.id).toBe(2);
    tasks = uploadsReducer(tasks, { type: "resolve", id: 1, overwrite: true });
    expect(tasks[0]).toMatchObject({ status: "queued", overwrite: true });
    tasks = uploadsReducer(tasks, { type: "resolve", id: 2, overwrite: false });
    expect(tasks[1]?.status).toBe("cancelled");
  });

  it("does not cancel finished tasks and clears them", () => {
    const done = uploadsReducer(added, { type: "done", id: 1 });
    expect(uploadsReducer(done, { type: "cancel", id: 1 })[0]?.status).toBe("done");
    expect(uploadsReducer(done, { type: "clear" }).map((t) => t.id)).toEqual([2]);
  });

  it("measures the batch", () => {
    const started = uploadsReducer(uploadsReducer(added, { type: "done", id: 1 }), { type: "progress", id: 2, sentBytes: 10 });
    expect(batchPercent(started)).toBe(50);
    expect(batchPercent([])).toBe(100);
  });

  it("marks a waiting retry until progress resumes", () => {
    const added = uploadsReducer([], { type: "add", files: [file("big.bin", 10)], dir: "", firstId: 1 });
    const waiting = uploadsReducer(added, { type: "retrying", id: 1 });
    expect(waiting[0]?.retrying).toBe(true);
    expect(uploadsReducer(waiting, { type: "progress", id: 1, sentBytes: 5 })[0]?.retrying).toBe(false);
  });
});
