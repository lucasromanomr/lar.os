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
});
