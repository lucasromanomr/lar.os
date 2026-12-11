// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError, api } from "@/api/client";
import type { SharesOverviewDto } from "@/api/generated/SharesOverviewDto";
import type { TimeMachineDto } from "@/api/generated/TimeMachineDto";
import { sharesApi } from "@/api/shares";
import { sharesErrorKey, useShares } from "./useShares";

const overview = { shares: [] } as unknown as SharesOverviewDto;
const timeMachine = { enabled: false } as unknown as TimeMachineDto;
const form = { name: "Media", path: "Media", readOnly: false, guestAccess: false, users: "lucas" };

beforeEach(() => {
  vi.spyOn(sharesApi, "overview").mockResolvedValue(overview);
  vi.spyOn(sharesApi, "timeMachine").mockResolvedValue(timeMachine);
  vi.spyOn(api, "authStatus").mockResolvedValue({ setupRequired: false, user: { username: "lucas", role: "admin" } });
});
afterEach(() => vi.restoreAllMocks());

async function ready() {
  const hook = renderHook(() => useShares());
  await waitFor(() => expect(hook.result.current.data.kind).toBe("ready"));
  return hook;
}

describe("useShares", () => {
  it("loads shares, Time Machine and who is signed in", async () => {
    const { result } = await ready();
    expect(result.current.data).toEqual({ kind: "ready", overview, timeMachine, user: "lucas" });
  });

  it("shows an error only when nothing was loaded yet", async () => {
    vi.mocked(sharesApi.overview).mockRejectedValueOnce(new ApiError(0, "network", "offline"));
    const failed = renderHook(() => useShares());
    await waitFor(() => expect(failed.result.current.data.kind).toBe("error"));

    const { result } = await ready();
    vi.mocked(sharesApi.overview).mockRejectedValueOnce(new ApiError(0, "network", "offline"));
    await act(() => result.current.refresh());
    expect(result.current.data.kind).toBe("ready");
  });

  it("creates or updates a share by id, then reloads", async () => {
    const create = vi.spyOn(sharesApi, "create").mockResolvedValue({} as never);
    const update = vi.spyOn(sharesApi, "update").mockResolvedValue({} as never);
    const { result } = await ready();
    vi.mocked(sharesApi.overview).mockClear();
    await act(async () => expect(await result.current.saveShare(form, null)).toBeNull());
    await act(async () => expect(await result.current.saveShare(form, 7)).toBeNull());
    expect(create).toHaveBeenCalledOnce();
    expect(update.mock.calls[0]?.[0]).toBe(7);
    expect(sharesApi.overview).toHaveBeenCalledTimes(2);
  });

  it("answers the message for a failed change and does not reload", async () => {
    vi.spyOn(sharesApi, "remove").mockRejectedValue(new ApiError(404, "not_found", "gone"));
    const { result } = await ready();
    vi.mocked(sharesApi.overview).mockClear();
    let key: string | null = null;
    await act(async () => void (key = await result.current.removeShare(3)));
    expect(key).toBe("settings.sharing.error.notFound");
    expect(sharesApi.overview).not.toHaveBeenCalled();
  });

  it("reports why the Samba setup failed and reloads the status either way", async () => {
    const setup = vi.spyOn(sharesApi, "setUpSamba").mockResolvedValueOnce({ changed: true, reloaded: false });
    const { result } = await ready();
    vi.mocked(sharesApi.overview).mockClear();
    await act(async () => expect(await result.current.setUpSamba()).toBe("reloadFailed"));
    setup.mockRejectedValueOnce(new ApiError(404, "not_found", "no smb.conf"));
    await act(async () => expect(await result.current.setUpSamba()).toBe("noSmbConf"));
    setup.mockResolvedValueOnce({ changed: true, reloaded: true });
    await act(async () => expect(await result.current.setUpSamba()).toBeNull());
    expect(sharesApi.overview).toHaveBeenCalledTimes(3);
  });
});

describe("sharesErrorKey", () => {
  it("maps codes to sharing messages, trial mode and unknown errors included", () => {
    expect(sharesErrorKey(new ApiError(409, "conflict", ""))).toBe("settings.sharing.error.nameTaken");
    expect(sharesErrorKey(new ApiError(503, "unavailable", ""))).toBe("settings.sharing.error.sambaMissing");
    expect(sharesErrorKey(new ApiError(403, "trial_mode", ""))).not.toBe("settings.sharing.error.generic");
    expect(sharesErrorKey(new Error("boom"))).toBe("settings.sharing.error.generic");
  });
});
