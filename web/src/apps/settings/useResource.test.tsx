// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useResource } from "./useResource";

describe("useResource", () => {
  it("loads, reports failures and reloads", async () => {
    const load = vi.fn<() => Promise<number>>().mockResolvedValueOnce(1).mockRejectedValueOnce(new Error("x")).mockResolvedValueOnce(3);
    const { result } = renderHook(() => useResource(load));
    await waitFor(() => expect(result.current.data).toBe(1));
    await act(() => result.current.reload());
    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.data).toBe(1);
    await act(() => result.current.reload());
    await waitFor(() => expect(result.current.data).toBe(3));
    expect(result.current.failed).toBe(false);
  });

  it("keeps a value set by the caller", async () => {
    const load = vi.fn(() => Promise.resolve("a"));
    const { result } = renderHook(() => useResource(load));
    await waitFor(() => expect(result.current.data).toBe("a"));
    act(() => result.current.set("b"));
    expect(result.current.data).toBe("b");
  });

  it("drops a read that was on its way when a change answers", async () => {
    let answer: (value: string) => void = () => {};
    const load = vi.fn().mockResolvedValueOnce("a").mockImplementationOnce(() => new Promise<string>((resolve) => { answer = resolve; }));
    const { result } = renderHook(() => useResource<string>(load));
    await waitFor(() => expect(result.current.data).toBe("a"));
    let reload: Promise<void> = Promise.resolve();
    act(() => { reload = result.current.reload(); });
    act(() => result.current.set("changed"));
    await act(async () => {
      answer("old");
      await reload;
    });
    expect(result.current.data).toBe("changed");
  });

  it("reads again when an update arrives before the first load", async () => {
    let first: (value: string[]) => void = () => {};
    const load = vi.fn().mockImplementationOnce(() => new Promise<string[]>((resolve) => { first = resolve; })).mockResolvedValueOnce(["x", "y"]);
    const { result } = renderHook(() => useResource<string[]>(load));
    act(() => result.current.set((list) => list && [...list, "y"]));
    await act(async () => first(["x"]));
    await waitFor(() => expect(result.current.data).toEqual(["x", "y"]));
    expect(load).toHaveBeenCalledTimes(2);
  });
});
