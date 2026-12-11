// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { usePolled } from "./usePolled";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const flush = () => act(async () => {
  await vi.advanceTimersByTimeAsync(0);
});

describe("usePolled", () => {
  it("asks again on every round and keeps the last answers", async () => {
    let n = 0;
    const { result } = renderHook(() => usePolled("k", () => Promise.resolve(++n), 1000, 3));
    await flush();
    expect(result.current.data).toBe(1);
    for (let i = 0; i < 4; i++) await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(result.current.samples).toEqual([3, 4, 5]);
  });

  it("keeps the old answer when a round fails, and says so", async () => {
    let fail = false;
    const { result } = renderHook(() => usePolled("k", () => (fail ? Promise.reject(new Error("x")) : Promise.resolve("ok")), 1000));
    await flush();
    fail = true;
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(result.current).toMatchObject({ data: "ok", failed: true });
  });

  it("starts over for a new key", async () => {
    const { result, rerender } = renderHook(({ key }) => usePolled(key, () => Promise.resolve(key), 1000, 5), { initialProps: { key: "a" } });
    await flush();
    rerender({ key: "b" });
    expect(result.current.samples).toEqual([]);
    await flush();
    expect(result.current.samples).toEqual(["b"]);
  });
});
