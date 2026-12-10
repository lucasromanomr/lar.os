import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { type ConfirmOutcome, startConfirmLoop } from "./confirmLoop";

class HttpError extends Error {
  constructor(readonly status: number) {
    super(`http ${status}`);
  }
}

function setup(confirm: (token: string, signal: AbortSignal) => Promise<void>, expiresInSeconds = 60) {
  const ticks: number[] = [];
  const done: ConfirmOutcome[] = [];
  const loop = startConfirmLoop({
    token: "t0k",
    expiresInSeconds,
    confirm,
    onTick: (s) => ticks.push(s),
    onDone: (o) => done.push(o),
  });
  return { loop, ticks, done };
}

describe("startConfirmLoop", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("keeps the change when the first confirmation succeeds", async () => {
    const confirm = vi.fn(() => Promise.resolve());
    const { done, ticks } = setup(confirm);
    await vi.advanceTimersByTimeAsync(0);
    expect(confirm).toHaveBeenCalledWith("t0k", expect.any(AbortSignal));
    expect(done).toEqual(["kept"]);
    expect(ticks[0]).toBe(60);
  });

  it("retries network errors every 2 s until one succeeds", async () => {
    let calls = 0;
    const confirm = vi.fn(() => (++calls < 3 ? Promise.reject(new HttpError(0)) : Promise.resolve()));
    const { done } = setup(confirm);
    await vi.advanceTimersByTimeAsync(1999);
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(done).toEqual([]);
    await vi.advanceTimersByTimeAsync(1);
    expect(confirm).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(2000);
    expect(confirm).toHaveBeenCalledTimes(3);
    expect(done).toEqual(["kept"]);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(confirm).toHaveBeenCalledTimes(3);
  });

  it("retries server errors and plain rejections too", async () => {
    let calls = 0;
    const confirm = vi.fn(() => {
      calls += 1;
      if (calls === 1) return Promise.reject(new HttpError(502));
      if (calls === 2) return Promise.reject(new TypeError("Failed to fetch"));
      return Promise.resolve();
    });
    const { done } = setup(confirm);
    await vi.advanceTimersByTimeAsync(4000);
    expect(done).toEqual(["kept"]);
  });

  it.each([404, 409])("stops with undone on %i", async (status) => {
    const confirm = vi.fn(() => Promise.reject(new HttpError(status)));
    const { done } = setup(confirm);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(done).toEqual(["undone"]);
  });

  it("gives up at the deadline and counts down every second", async () => {
    const confirm = vi.fn(() => Promise.reject(new HttpError(0)));
    const { done, ticks } = setup(confirm, 5);
    await vi.advanceTimersByTimeAsync(5000);
    expect(ticks).toEqual([5, 4, 3, 2, 1, 0]);
    expect(done).toEqual(["undone"]);
    expect(confirm).toHaveBeenCalledTimes(3);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(done).toEqual(["undone"]);
  });

  it("abandon stops confirming and reports undone at the deadline", async () => {
    const confirm = vi.fn(() => Promise.reject(new HttpError(0)));
    const { loop, done } = setup(confirm, 6);
    await vi.advanceTimersByTimeAsync(0);
    loop.abandon();
    await vi.advanceTimersByTimeAsync(5000);
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(done).toEqual([]);
    await vi.advanceTimersByTimeAsync(1000);
    expect(done).toEqual(["undone"]);
  });

  it("cancel stops without reporting", async () => {
    const confirm = vi.fn(() => Promise.reject(new HttpError(0)));
    const { loop, done } = setup(confirm, 4);
    loop.cancel();
    await vi.advanceTimersByTimeAsync(10_000);
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(done).toEqual([]);
  });

  it("ignores a success that arrives after abandon was too late to stop it", async () => {
    let resolve: () => void = () => {};
    const confirm = vi.fn(() => new Promise<void>((r) => (resolve = r)));
    const { loop, done } = setup(confirm);
    loop.abandon();
    resolve();
    await vi.advanceTimersByTimeAsync(0);
    // The server already kept it: reporting "kept" is the truth.
    expect(done).toEqual(["kept"]);
  });

  it("aborts an attempt that stalls and tries again", async () => {
    const signals: AbortSignal[] = [];
    const confirm = vi.fn((_token: string, signal: AbortSignal) => {
      signals.push(signal);
      if (signals.length > 1) return Promise.resolve();
      // Never answers by itself; only the abort ends it.
      return new Promise<void>((_resolve, reject) => signal.addEventListener("abort", () => reject(new HttpError(0))));
    });
    const { done } = setup(confirm);
    await vi.advanceTimersByTimeAsync(4999);
    expect(signals[0]?.aborted).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(signals[0]?.aborted).toBe(true);
    await vi.advanceTimersByTimeAsync(2000);
    expect(confirm).toHaveBeenCalledTimes(2);
    expect(done).toEqual(["kept"]);
  });
});
