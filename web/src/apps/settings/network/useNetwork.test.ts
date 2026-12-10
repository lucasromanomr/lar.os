// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { NetworkStatusDto } from "@/api/generated/NetworkStatusDto";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { networkApi } from "@/api/network";
import { useNetwork } from "./useNetwork";

const status = (pending: unknown = null) => ({ pending }) as unknown as NetworkStatusDto;
const home = { ssid: "Home" } as unknown as WifiNetworkDto;

beforeEach(() => {
  vi.spyOn(networkApi, "status").mockResolvedValue(status());
  vi.spyOn(networkApi, "networks").mockResolvedValue([home]);
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("useNetwork", () => {
  it("loads the status and the visible networks", async () => {
    const { result } = renderHook(() => useNetwork());
    await waitFor(() => expect(result.current.data).toEqual({ kind: "ready", status: status(), networks: [home] }));
  });

  it("still shows the wired side without a Wi-Fi adapter", async () => {
    vi.mocked(networkApi.networks).mockRejectedValue(new ApiError(503, "unavailable", "no wifi"));
    const { result } = renderHook(() => useNetwork());
    await waitFor(() => expect(result.current.data).toMatchObject({ kind: "ready", networks: [] }));
  });

  it("says when the machine has no NetworkManager", async () => {
    vi.mocked(networkApi.status).mockRejectedValue(new ApiError(503, "unavailable", "no NetworkManager"));
    const { result } = renderHook(() => useNetwork());
    await waitFor(() => expect(result.current.data.kind).toBe("unavailable"));
  });

  it("keeps the screen when a refresh fails during a change", async () => {
    const { result } = renderHook(() => useNetwork());
    await waitFor(() => expect(result.current.data.kind).toBe("ready"));
    vi.mocked(networkApi.status).mockRejectedValue(new ApiError(0, "network", "offline"));
    await act(() => result.current.refresh());
    expect(result.current.data.kind).toBe("ready");
  });

  it("reads again every 3 s while a change awaits confirmation", async () => {
    vi.useFakeTimers();
    vi.mocked(networkApi.status).mockResolvedValue(status({ token: "t" }));
    renderHook(() => useNetwork());
    await act(() => vi.advanceTimersByTimeAsync(0));
    const before = vi.mocked(networkApi.status).mock.calls.length;
    await act(() => vi.advanceTimersByTimeAsync(6000));
    expect(vi.mocked(networkApi.status).mock.calls.length).toBe(before + 2);
  });

  it("scans, waits for the results to settle, then reloads", async () => {
    vi.useFakeTimers();
    const scan = vi.spyOn(networkApi, "scan").mockResolvedValue(undefined);
    const { result } = renderHook(() => useNetwork());
    await act(() => vi.advanceTimersByTimeAsync(0));
    let done = false;
    act(() => void result.current.scan().then(() => (done = true)));
    expect(result.current.scanning).toBe(true);
    expect(scan).toHaveBeenCalledOnce();
    await act(() => vi.advanceTimersByTimeAsync(3999));
    expect(done).toBe(false);
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(done).toBe(true);
    expect(result.current.scanning).toBe(false);
  });

  it("a failed scan keeps the current list", async () => {
    vi.spyOn(networkApi, "scan").mockRejectedValue(new ApiError(0, "network", "offline"));
    const { result } = renderHook(() => useNetwork());
    await waitFor(() => expect(result.current.data.kind).toBe("ready"));
    await act(() => result.current.scan());
    expect(result.current.scanning).toBe(false);
    expect(result.current.data).toMatchObject({ networks: [home] });
  });
});
