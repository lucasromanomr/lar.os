// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import { type FileEntry, filesApi } from "@/api/files";
import { t } from "@/i18n";
import { useFileActions } from "./useFileActions";
import { setFilesPrefs } from "./useFilesPrefs";

const entry = (path: string, kind: FileEntry["kind"] = "file") =>
  ({ path, name: path.split("/").pop() ?? path, kind, sizeBytes: 1, modified: "" }) as FileEntry;

afterEach(() => {
  vi.restoreAllMocks();
  setFilesPrefs({ confirmTrash: false });
});

function setup(dir = "Docs") {
  const reload = vi.fn();
  const setNotice = vi.fn();
  const hook = renderHook(() => useFileActions(dir, reload, setNotice));
  return { ...hook, reload, setNotice };
}

describe("useFileActions", () => {
  it("creates a folder inside the open one, then closes the dialog and reloads", async () => {
    const mkdir = vi.spyOn(filesApi, "mkdir").mockResolvedValue(entry("Docs/New"));
    const { result, reload } = setup();
    act(() => result.current.setDialog({ mode: "newFolder" }));
    let error: string | null = "unset";
    await act(async () => void (error = await result.current.submitName("New")));
    expect(mkdir).toHaveBeenCalledWith("Docs/New");
    expect(error).toBeNull();
    expect(result.current.dialog).toBeNull();
    expect(reload).toHaveBeenCalledOnce();
  });

  it("keeps the rename dialog open with a translated sentence when the name is taken", async () => {
    vi.spyOn(filesApi, "rename").mockRejectedValue(new ApiError(409, "conflict", "Docs/b already exists"));
    const { result, reload } = setup();
    act(() => result.current.setDialog({ mode: "rename", entry: entry("Docs/a") }));
    let error: string | null = null;
    await act(async () => void (error = await result.current.submitName("b")));
    expect(error).toBe(t("files.error.conflict"));
    expect(result.current.dialog).not.toBeNull();
    expect(reload).not.toHaveBeenCalled();
  });

  it("trashes every item, reports the first failure and reloads", async () => {
    const trash = vi
      .spyOn(filesApi, "trash")
      .mockResolvedValueOnce({} as never)
      .mockRejectedValueOnce(new ApiError(403, "forbidden", "no"));
    const { result, reload, setNotice } = setup();
    await act(async () => result.current.trash([entry("Docs/a"), entry("Docs/b")]));
    expect(trash).toHaveBeenCalledTimes(2);
    expect(setNotice).toHaveBeenCalledWith(t("files.error.forbidden"));
    expect(reload).toHaveBeenCalledOnce();
    expect(result.current.leaving.size).toBe(0);
  });

  it("asks first when Settings says to confirm, and does nothing on cancel", async () => {
    setFilesPrefs({ confirmTrash: true });
    const trash = vi.spyOn(filesApi, "trash").mockResolvedValue({} as never);
    const { result } = setup();
    act(() => result.current.trash([entry("Docs/a")]));
    expect(trash).not.toHaveBeenCalled();
    expect(result.current.confirmTrash?.entries).toHaveLength(1);
    act(() => result.current.confirmTrash?.cancel());
    expect(result.current.confirmTrash).toBeNull();
    act(() => result.current.trash([entry("Docs/a")]));
    await act(async () => result.current.confirmTrash?.confirm());
    expect(trash).toHaveBeenCalledWith("Docs/a");
  });

  it("downloads files and skips folders", () => {
    const clicks: string[] = [];
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      clicks.push(this.download);
    });
    const { result } = setup();
    result.current.download([entry("Docs/a.pdf"), entry("Docs/Sub", "dir")]);
    expect(clicks).toEqual(["a.pdf"]);
    expect(document.querySelector("a")).toBeNull();
  });
});
