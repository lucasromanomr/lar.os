// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { filesRequests } from "../openFilesAt";
import { findItem, useFilesRequests, useRevealScroll } from "./useReveal";

describe("useFilesRequests", () => {
  it("goes to the folder and reveals the named item, counting repeated requests", () => {
    const go = vi.fn();
    const { result } = renderHook(() => useFilesRequests(go));
    act(() => filesRequests.send({ dir: "Media", select: "Media/a.mkv" }));
    expect(go).toHaveBeenLastCalledWith("Media");
    expect(result.current).toEqual({ dir: "Media", path: "Media/a.mkv", seq: 1 });
    act(() => filesRequests.send({ dir: "Media", select: "Media/a.mkv" }));
    expect(result.current?.seq).toBe(2);
    act(() => filesRequests.send({ dir: "Docs" }));
    expect(go).toHaveBeenLastCalledWith("Docs");
    expect(result.current).toBeUndefined();
  });
});

describe("useRevealScroll", () => {
  it("scrolls the item into view once it is on screen, once per request", () => {
    const item = document.createElement("div");
    item.setAttribute("data-path", 'Docs/"odd" name.txt');
    const scroll = vi.fn();
    item.scrollIntoView = scroll;
    const reveal = { dir: "Docs", path: 'Docs/"odd" name.txt', seq: 1 };
    const { rerender } = renderHook(({ ready }) => useRevealScroll(reveal, ready), { initialProps: { ready: false } });
    document.body.append(item);
    expect(scroll).not.toHaveBeenCalled();
    rerender({ ready: true });
    rerender({ ready: true });
    expect(scroll).toHaveBeenCalledTimes(1);
    expect(findItem(reveal.path)).toBe(item);
    item.remove();
  });
});
