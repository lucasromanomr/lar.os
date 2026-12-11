// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { FileEntry } from "@/api/files";
import * as fileText from "@/api/fileText";
import { useTextFile } from "./useTextFile";

const entry = (sizeBytes = 10): FileEntry => ({ name: "notes.md", path: "docs/notes.md", kind: "file", sizeBytes, modified: "2026-12-11T10:00:00Z" });

describe("useTextFile", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    vi.spyOn(fileText, "readWholeText").mockResolvedValue({ text: "# Hi", modified: "2026-12-11T10:00:05Z" });
  });

  it("saves only over the version it loaded and tracks edits", async () => {
    const save = vi.spyOn(fileText, "saveText").mockResolvedValue({ ...entry(), modified: "2026-12-11T10:01:00Z" });
    const { result } = renderHook(() => useTextFile(entry()));
    await waitFor(() => expect(result.current.state).toEqual({ status: "ready", text: "# Hi" }));
    act(() => result.current.changed("# Hi!"));
    expect(result.current.dirty).toBe(true);
    act(() => result.current.changed("# Hi"));
    expect(result.current.dirty).toBe(false);
    await act(async () => void (await result.current.save("# Hello")));
    expect(save).toHaveBeenCalledWith("docs/notes.md", "# Hello", { expected: "2026-12-11T10:00:05Z" });
    await act(async () => void (await result.current.save("# Again")));
    expect(save).toHaveBeenLastCalledWith("docs/notes.md", "# Again", { expected: "2026-12-11T10:01:00Z" });
  });

  it("raises a conflict when the file changed elsewhere, and keep-mine overwrites", async () => {
    const save = vi.spyOn(fileText, "saveText").mockRejectedValueOnce(new ApiError(409, "changed_elsewhere", "x"));
    const { result } = renderHook(() => useTextFile(entry()));
    await waitFor(() => expect(result.current.state.status).toBe("ready"));
    let ok = true;
    await act(async () => void (ok = await result.current.save("mine")));
    expect(ok).toBe(false);
    expect(result.current.conflict).toBe(true);
    save.mockResolvedValueOnce(entry());
    await act(async () => void (await result.current.save("mine", true)));
    expect(save).toHaveBeenLastCalledWith("docs/notes.md", "mine", "overwrite");
    expect(result.current.conflict).toBe(false);
  });

  it("refuses files too big to edit without reading them", () => {
    const { result } = renderHook(() => useTextFile(entry(fileText.MAX_EDIT_BYTES + 1)));
    expect(result.current.state).toEqual({ status: "failed", code: "text_too_large" });
    expect(fileText.readWholeText).not.toHaveBeenCalled();
  });
});
