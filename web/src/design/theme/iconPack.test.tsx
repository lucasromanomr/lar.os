// @vitest-environment happy-dom
import { act, render, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Folder } from "../icons/catalog";
import { parseIconPack, useIconPack } from "./iconPack";

describe("icon pack choice", () => {
  it("reads a stored value, anything unknown is Hugeicons", () => {
    expect(parseIconPack("phosphor")).toBe("phosphor");
    expect(parseIconPack("nope")).toBe("hugeicons");
    expect(parseIconPack(null)).toBe("hugeicons");
  });

  it("loads the chosen pack, stores it, and goes back to Hugeicons", async () => {
    const { container } = render(<Folder />);
    const { result } = renderHook(() => useIconPack());
    act(() => result.current[1]("phosphor"));
    expect(localStorage.getItem("lar.iconPack")).toBe("phosphor");
    expect(document.documentElement.dataset.iconPack).toBe("phosphor");
    await waitFor(() => expect(container.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 256 256"));
    act(() => result.current[1]("hugeicons"));
    expect(localStorage.getItem("lar.iconPack")).toBeNull();
    expect(container.querySelector("svg")?.getAttribute("viewBox")).toBe("0 0 24 24");
  });
});
