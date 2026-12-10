// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setTransport } from "@/api/client";
import type { ChangeDto } from "@/api/generated/ChangeDto";
import { useNetworkChange } from "./useNetworkChange";

afterEach(() => setTransport(() => Promise.reject(new Error("no network in tests"))));

describe("useNetworkChange", () => {
  it("does not confirm a change that finishes after the page closed", async () => {
    const calls: string[] = [];
    setTransport((url) => {
      calls.push(url);
      return Promise.resolve(new Response(null, { status: 204 }));
    });
    const onSettled = vi.fn();
    const { result, unmount } = renderHook(() => useNetworkChange(onSettled));
    let finish: (change: ChangeDto) => void = () => {};
    let running: Promise<void> = Promise.resolve();
    act(() => {
      running = result.current.run(() => new Promise<ChangeDto>((resolve) => { finish = resolve; }));
    });
    unmount();
    finish({ token: "ab", expiresInSeconds: 60 });
    await running;
    expect(calls).toEqual([]);
    expect(onSettled).not.toHaveBeenCalled();
  });

  it("settles at once when the change was final and has nothing to confirm", async () => {
    const calls: string[] = [];
    setTransport((url) => {
      calls.push(url);
      return Promise.resolve(new Response(null, { status: 204 }));
    });
    const onSettled = vi.fn();
    const { result } = renderHook(() => useNetworkChange(onSettled));
    await act(() => result.current.run(() => Promise.resolve(null)));
    expect(result.current.state).toEqual({ phase: "idle" });
    expect(result.current.busy).toBe(false);
    expect(onSettled).toHaveBeenCalledTimes(1);
    expect(calls).toEqual([]);
  });
});
