// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { requestChannel } from "./requestChannel";

describe("requestChannel", () => {
  it("hands a request sent before mounting to the receiver once", () => {
    const channel = requestChannel<string>();
    channel.send("early");
    const onRequest = vi.fn();
    const first = renderHook(() => channel.useRequests(onRequest));
    expect(onRequest).toHaveBeenCalledWith("early");
    first.unmount();
    const again = vi.fn();
    renderHook(() => channel.useRequests(again));
    expect(again).not.toHaveBeenCalled();
  });

  it("delivers requests sent while mounted", () => {
    const channel = requestChannel<number>();
    const onRequest = vi.fn();
    renderHook(() => channel.useRequests(onRequest));
    act(() => channel.send(1));
    act(() => channel.send(2));
    expect(onRequest.mock.calls).toEqual([[1], [2]]);
  });
});
