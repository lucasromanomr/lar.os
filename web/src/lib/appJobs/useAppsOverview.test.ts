// @vitest-environment happy-dom
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { useLoadApps } from "./useAppsOverview";

const api = vi.hoisted(() => ({ overview: vi.fn(), notify: vi.fn() }));
vi.mock("@/api/apps", () => ({ appsApi: api }));
vi.mock("./appEvents", () => ({ notifyAppsChanged: api.notify }));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.useRealTimers();
});

it("rechecks an unavailable page only briefly and stops when it responds", async () => {
  vi.useFakeTimers();
  api.overview.mockResolvedValue({ apps: [{ id: "app", presence: "unavailable" }] });
  const { rerender } = renderHook((version) => useLoadApps(version), { initialProps: 1 });
  await act(async () => {});
  await act(async () => { await vi.advanceTimersByTimeAsync(5000); });
  expect(api.notify).toHaveBeenCalledTimes(1);
  rerender(2);
  await act(async () => {});
  await act(async () => { await vi.advanceTimersByTimeAsync(60000); });
  expect(api.notify).toHaveBeenCalledTimes(6);

  api.overview.mockResolvedValue({ apps: [{ id: "app", presence: "running" }] });
  rerender(3);
  await act(async () => {});
  await act(async () => { await vi.advanceTimersByTimeAsync(30000); });
  expect(api.notify).toHaveBeenCalledTimes(6);
});
