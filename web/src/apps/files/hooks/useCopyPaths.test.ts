// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { t } from "@/i18n";
import { getClip, setClip } from "../lib/clipboard";
import { useCopyPaths } from "./useCopyPaths";

const entry = { path: "Photos/2026", kind: "dir", name: "2026", sizeBytes: 0, modified: "" } as const;

afterEach(() => {
  setClip(null);
  vi.unstubAllGlobals();
});

it("only writes logical names and keeps the pending file cut", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  const { result } = renderHook(() => useCopyPaths(vi.fn()));
  setClip({ mode: "cut", entries: [entry] });
  await act(() => result.current.copyPaths([entry, { ...entry, path: "Other" }]));
  expect(writeText).toHaveBeenCalledWith("Photos/2026\nOther");
  expect(getClip()?.mode).toBe("cut");
  expect(result.current.copied).toBe(t("files.selection.copiedMany"));
});

it("offers selectable text when the clipboard is blocked or missing", async () => {
  const { result } = renderHook(() => useCopyPaths(vi.fn()));
  for (const clipboard of [undefined, { writeText: vi.fn().mockRejectedValue(new Error("denied")) }]) {
    vi.stubGlobal("navigator", { clipboard });
    await act(() => result.current.copyPaths([entry]));
    expect(result.current.manual).toBe(entry.path);
    expect(result.current.copied).toBeNull();
    act(() => result.current.dismiss());
    expect(result.current.manual).toBeNull();
  }
});

it("reports unsafe entries without writing anything", async () => {
  const writeText = vi.fn();
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  const error = vi.fn();
  const { result } = renderHook(() => useCopyPaths(error));
  await act(() => result.current.copyPaths([{ ...entry, path: "/outside" }]));
  expect(writeText).not.toHaveBeenCalled();
  expect(error).toHaveBeenCalledWith(t("files.selection.invalid"));
});
