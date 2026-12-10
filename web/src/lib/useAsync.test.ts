// @vitest-environment happy-dom
import { renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useAsync } from "./useAsync";

describe("useAsync", () => {
  it("drops answers of an older key", async () => {
    let resolveSlow: (v: string) => void = () => {};
    const slow = new Promise<string>((r) => (resolveSlow = r));
    const { result, rerender } = renderHook(({ k }) => useAsync(k, () => (k === "a" ? slow : Promise.resolve("b"))), { initialProps: { k: "a" } });
    rerender({ k: "b" });
    await waitFor(() => expect(result.current.data).toBe("b"));
    resolveSlow("a");
    await slow;
    expect(result.current.data).toBe("b");
  });

  it("reports failures for the current key", async () => {
    const { result } = renderHook(() => useAsync("x", () => Promise.reject(new Error("down"))));
    await waitFor(() => expect(result.current.failed).toBe(true));
    expect(result.current.data).toBeUndefined();
  });
});
