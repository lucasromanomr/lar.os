// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useOpenAppRequests } from "../openRequests";
import { openAppSettings, useAppSettingsTarget } from "./openAppSettings";

describe("openAppSettings", () => {
  it("opens the Apps window and points it at the app and section", () => {
    const open = vi.fn();
    renderHook(() => useOpenAppRequests(open));
    const target = renderHook(() => useAppSettingsTarget());
    act(() => openAppSettings("movie-night", "ports"));
    expect(open).toHaveBeenCalledWith("installed");
    const first = target.result.current;
    expect(first).toMatchObject({ appId: "movie-night", section: "ports" });
    act(() => openAppSettings("movie-night", "ports"));
    expect(target.result.current?.seq).toBe((first?.seq ?? 0) + 1);
  });
});
