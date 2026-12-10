// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { type FileEntry, filesApi } from "@/api/files";
import { t } from "@/i18n";
import { getClip, setClip } from "../lib/clipboard";
import { useEntryOps } from "./useEntryOps";

const entry = (path: string, kind: FileEntry["kind"] = "file") =>
  ({ path, name: path.split("/").pop() ?? path, kind, sizeBytes: 1, modified: "" }) as FileEntry;

afterEach(() => {
  vi.restoreAllMocks();
  setClip(null);
});

function setup(dir = "Docs") {
  const reload = vi.fn();
  const setNotice = vi.fn();
  const hook = renderHook(() => useEntryOps(dir, reload, setNotice));
  return { ...hook, reload, setNotice };
}

describe("useEntryOps", () => {
  it("pastes copies one after the other into the open folder", async () => {
    const order: string[] = [];
    vi.spyOn(filesApi, "copy").mockImplementation(async (from) => {
      order.push(from);
      return entry(from);
    });
    const { result, reload } = setup();
    act(() => result.current.copy([entry("Photos/a"), entry("Photos/b")]));
    await act(() => result.current.paste());
    expect(order).toEqual(["Photos/a", "Photos/b"]);
    expect(vi.mocked(filesApi.copy).mock.calls.every(([, to]) => to === "Docs")).toBe(true);
    expect(getClip()?.mode).toBe("copy");
    expect(reload).toHaveBeenCalledOnce();
    expect(result.current.busy).toBeNull();
  });

  it("a cut moves once, empties the clipboard and never moves a folder into itself", async () => {
    const move = vi.spyOn(filesApi, "move").mockResolvedValue(entry("x"));
    const { result } = setup();
    act(() => result.current.cut([entry("Docs", "dir"), entry("Photos/a")]));
    await act(() => result.current.paste("Docs/Sub"));
    expect(move.mock.calls).toEqual([["Photos/a", "Docs/Sub"]]);
    expect(getClip()).toBeNull();
  });

  it("stops at the first failure and says why", async () => {
    const copy = vi.spyOn(filesApi, "copy").mockRejectedValue(new ApiError(0, "network", "offline"));
    const { result, reload, setNotice } = setup();
    await act(() => result.current.duplicate([entry("Docs/a"), entry("Docs/b")]));
    expect(copy).toHaveBeenCalledOnce();
    expect(copy).toHaveBeenCalledWith("Docs/a", "Docs");
    expect(setNotice).toHaveBeenCalledWith(t("files.error.network"));
    expect(reload).toHaveBeenCalledOnce();
  });

  it("compresses the chosen items in one call and extracts an archive", async () => {
    const compress = vi.spyOn(filesApi, "compress").mockResolvedValue(entry("Docs/Archive.zip"));
    const extract = vi.spyOn(filesApi, "extract").mockResolvedValue(entry("Docs/a"));
    const { result } = setup();
    await act(() => result.current.compress([entry("Docs/a"), entry("Docs/b")]));
    await act(() => result.current.extract(entry("Docs/a.zip")));
    expect(compress).toHaveBeenCalledWith(["Docs/a", "Docs/b"]);
    expect(extract).toHaveBeenCalledWith("Docs/a.zip");
  });

  it("does nothing with an empty clipboard", async () => {
    const { result, reload } = setup();
    await act(() => result.current.paste());
    expect(reload).not.toHaveBeenCalled();
  });
});
