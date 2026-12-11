// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { parseCollapsed, resetSidebars, useSidebarOpen } from "./useSidebarOpen";

describe("useSidebarOpen", () => {
  beforeEach(() => resetSidebars());

  it("starts open, remembers a collapse per app and shares it between windows", () => {
    const settings = renderHook(() => useSidebarOpen("settings"));
    const other = renderHook(() => useSidebarOpen("settings"));
    const store = renderHook(() => useSidebarOpen("store"));
    expect(settings.result.current[0]).toBe(true);
    act(() => settings.result.current[2]());
    expect(settings.result.current[0]).toBe(false);
    expect(other.result.current[0]).toBe(false);
    expect(store.result.current[0]).toBe(true);
    expect(localStorage.getItem("lar.sidebar")).toBe('["settings"]');
    act(() => other.result.current[1](true));
    expect(settings.result.current[0]).toBe(true);
    expect(localStorage.getItem("lar.sidebar")).toBeNull();
  });

  it("ignores a malformed stored value", () => {
    expect(parseCollapsed("{")).toEqual([]);
    expect(parseCollapsed('{"a":1}')).toEqual([]);
    expect(parseCollapsed('["files", 3]')).toEqual(["files"]);
    expect(parseCollapsed(null)).toEqual([]);
  });
});
