// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_LAYOUT } from "./homeLayout";
import { homeLayout, resetHome, updateHome, useHomeLayout } from "./homeStore";

afterEach(() => {
  localStorage.clear();
  resetHome();
  vi.restoreAllMocks();
});

describe("homeStore", () => {
  it("starts from the default layout, and from it again when storage is broken", () => {
    expect(homeLayout()).toEqual(DEFAULT_LAYOUT);
    resetHome();
    localStorage.setItem("lar.home", "{broken");
    expect(homeLayout()).toEqual(DEFAULT_LAYOUT);
  });

  it("reads a stored layout through the parser", () => {
    localStorage.setItem("lar.home", JSON.stringify({ widgets: [{ id: "u", kind: "uptime" }, { id: "x", kind: "nope" }], apps: ["files"] }));
    expect(homeLayout()).toEqual({ widgets: [{ id: "u", kind: "uptime", size: "small", info: [] }], apps: ["files"], dock: null, hidden: [], pins: {} });
  });

  it("saves each change on this device and re-renders its users", () => {
    const { result } = renderHook(() => useHomeLayout());
    act(() => updateHome((layout) => ({ ...layout, apps: ["terminal", "files"] })));
    expect(result.current.apps).toEqual(["terminal", "files"]);
    resetHome();
    expect(homeLayout().apps).toEqual(["terminal", "files"]);
  });

  it("keeps the change for this visit when storage refuses it", () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    updateHome((layout) => ({ ...layout, widgets: [] }));
    expect(homeLayout().widgets).toEqual([]);
  });
});
