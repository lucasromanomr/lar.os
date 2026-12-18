// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { updatesApi } from "@/api/updates";
import type { UpdateStatusDto } from "@/api/generated/UpdateStatusDto";
import { useUpdateOffer } from "./useUpdateOffer";

it("refreshes the cached offer every minute and stops polling while the page is hidden", async () => {
  const status = {
    enabled: true, channel: "stable", state: "idle", currentVersion: "0.4.0", latest: null,
    updateAvailable: false, autoInstall: false, progress: null, errorCode: null, retryAt: null, lastCheckedAt: null,
  } satisfies UpdateStatusDto;
  vi.useFakeTimers();
  const read = vi.spyOn(updatesApi, "status").mockResolvedValue(status);
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(false);
  const { result, unmount } = renderHook(useUpdateOffer);
  try {
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(read).toHaveBeenCalledOnce();
    read.mockResolvedValue({ ...status, latest: { version: "0.4.1", publishedAt: null, notes: "", notesUrl: "" }, updateAvailable: true });
    await act(() => vi.advanceTimersByTimeAsync(59_999));
    expect(result.current).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(result.current).toBe("0.4.1");
    expect(read).toHaveBeenCalledTimes(2);
    hidden.mockReturnValue(true);
    document.dispatchEvent(new Event("visibilitychange"));
    await act(() => vi.advanceTimersByTimeAsync(180_000));
    expect(read).toHaveBeenCalledTimes(2);
    hidden.mockReturnValue(false);
    read.mockResolvedValue(status);
    await act(async () => { document.dispatchEvent(new Event("visibilitychange")); });
    expect(result.current).toBeNull();
    expect(read).toHaveBeenCalledTimes(3);
  } finally {
    unmount();
    hidden.mockRestore();
    read.mockRestore();
    vi.useRealTimers();
  }
});
