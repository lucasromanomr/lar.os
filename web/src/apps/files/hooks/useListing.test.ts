// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { useListing } from "./useListing";

describe("useListing", () => {
  it("keeps the items while a new version of the same key loads", async () => {
    let resolve: (items: string[]) => void = () => {};
    let calls = 0;
    const load = () => {
      calls += 1;
      return calls === 1 ? Promise.resolve(["a"]) : new Promise<string[]>((r) => (resolve = r));
    };
    const { result, rerender } = renderHook(({ version }) => useListing("/docs", load, version), { initialProps: { version: 0 } });
    await waitFor(() => expect(result.current.status).toBe("ready"));

    rerender({ version: 1 });
    expect(result.current).toMatchObject({ status: "loading", items: ["a"] });
    await act(async () => resolve(["a", "b"]));
    expect(result.current).toMatchObject({ status: "ready", items: ["a", "b"] });
  });

  it("drops the items when the key changes", async () => {
    const { result, rerender } = renderHook(({ key }) => useListing(key, () => new Promise<string[]>(() => {})), { initialProps: { key: "/a" } });
    rerender({ key: "/b" });
    expect(result.current.status).toBe("loading");
    expect(result.current.items).toBeUndefined();
  });
});
