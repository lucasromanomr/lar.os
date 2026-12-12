// @vitest-environment happy-dom
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { filesApi, type FileEntry } from "@/api/files";
import { setCurrentUser } from "@/auth/currentUser";
import { filesPrefs, setFilesPrefs, useFilesPrefs } from "./useFilesPrefs";
import { type Collection, useFolder } from "./useFolder";
import { useHistoryNav } from "./useHistoryNav";
import { clearRecents, loadRecents, recordOpened } from "./useRecents";

const file = (path: string, sizeBytes: number): FileEntry => ({ path, name: path, kind: "file", sizeBytes, modified: "" });
const entries = [file("abc", 20), file("abd", 50)];
const descending = { key: "size", ascending: false } as const;
const signIn = (username: string) => setCurrentUser({ username, role: "member" });
type Place = { path: string; collection?: Collection };
const root: Place = { path: "" };
const usePlace = ({ path, collection }: Place) => useFolder(path, 0, collection);

beforeEach(({ task }) => {
  signIn(task.name);
  vi.spyOn(filesApi, "list").mockResolvedValue({ path: "", entries });
  vi.spyOn(filesApi, "tagged").mockResolvedValue({ entries, truncated: false });
});

afterEach(() => {
  setCurrentUser(null);
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("Files location preferences", () => {
  it("shares each folder's order with other windows and keeps the default live for untouched locations", async () => {
    const { result, rerender } = renderHook(usePlace, { initialProps: root });
    const other = renderHook(() => useFolder("", 0));
    await waitFor(() => expect(result.current.entries).toEqual(entries));
    act(() => result.current.setSort(descending));
    expect(result.current.entries).toEqual([...entries].reverse());
    expect(other.result.current.sort).toEqual(descending);
    rerender({ path: "a" });
    expect(result.current.sort).toEqual({ key: "name", ascending: true });
    const changed = { key: "modified", ascending: false } as const;
    act(() => setFilesPrefs({ sort: changed }));
    expect(result.current.sort).toEqual(changed);
    rerender({ path: "" });
    expect(result.current.sort).toEqual(descending);
    act(() => result.current.setSort(null));
    expect(other.result.current.sort).toEqual(changed);
  });

  it("isolates root, tags and search without saving query text", async () => {
    const { result, rerender } = renderHook(usePlace, { initialProps: root });
    act(() => result.current.setQuery("private"));
    act(() => result.current.setSort(descending));
    expect(JSON.stringify(filesPrefs())).not.toContain("private");
    act(() => result.current.setQuery(""));
    expect(result.current.hasSavedSort).toBe(false);
    const red: Collection = { kind: "tag", color: "red" };
    rerender({ path: "", collection: red });
    act(() => result.current.setSort(descending));
    rerender({ path: "", collection: { kind: "tag", color: "blue" } });
    expect(result.current.hasSavedSort).toBe(false);
    rerender({ path: "", collection: red });
    await waitFor(() => expect(result.current.entries[0]?.name).toBe("abd"));
  });

  it("keeps newest first while filtering Recents, restores that order and clears an open list", async () => {
    entries.forEach(recordOpened);
    const { result } = renderHook(() => useFolder("", 0, { kind: "recents" }));
    await waitFor(() => expect(result.current.entries[0]?.name).toBe("abd"));
    act(() => result.current.setQuery("ab"));
    expect(result.current.sort).toBeNull();
    expect(result.current.entries[0]?.name).toBe("abd");
    act(() => result.current.setSort({ key: "name", ascending: true }));
    expect(result.current.entries[0]?.name).toBe("abc");
    act(() => result.current.setSort(null));
    expect(result.current.entries[0]?.name).toBe("abd");
    act(clearRecents);
    await waitFor(() => expect(result.current.entries).toEqual([]));
  });

  it("leaves Recents, removes back and forward targets, and pauses recording while hidden", async () => {
    recordOpened(entries[0]!);
    const { result } = renderHook(useHistoryNav);
    act(() => result.current.go({ kind: "recents" }));
    act(() => result.current.go({ kind: "dir", path: "docs" }));
    act(() => result.current.goBack());
    act(() => setFilesPrefs({ showRecents: false }));
    expect(result.current.location).toEqual({ kind: "dir", path: "" });
    expect(result.current.canBack).toBe(false);
    recordOpened(entries[1]!);
    expect(await loadRecents()).toEqual([]);
    expect(filesApi.list).not.toHaveBeenCalled();
    act(() => setFilesPrefs({ showRecents: true }));
    act(() => result.current.goForward());
    expect(result.current.location).toEqual({ kind: "dir", path: "docs" });
    expect(await loadRecents()).toEqual([entries[0]]);
  });

  it("reads legacy defaults but never shares history or overrides between accounts", async () => {
    localStorage.setItem("lar.files", JSON.stringify({ view: "list" }));
    localStorage.setItem("lar.files.recents", JSON.stringify([{ path: "abc", openedAt: 1 }]));
    signIn("ana");
    expect(filesPrefs().view).toBe("list");
    expect(await loadRecents()).toEqual([]);
    recordOpened(entries[1]!);
    const window = renderHook(() => useFolder("", 0));
    act(() => window.result.current.setSort(descending));
    window.unmount();
    signIn("maria");
    expect(filesPrefs().sorts).toEqual([]);
    expect(await loadRecents()).toEqual([]);
    signIn("ana");
    expect(filesPrefs().sorts).toEqual([{ location: "", sort: descending }]);
    expect(await loadRecents()).toEqual([entries[1]]);
  });

  it("follows changes in another browser tab", () => {
    signIn("bea");
    const { result } = renderHook(useFilesPrefs);
    const key = "lar.files:bea";
    localStorage.setItem(key, JSON.stringify({ showRecents: false }));
    act(() => { window.dispatchEvent(new StorageEvent("storage", { key })); });
    expect(result.current.showRecents).toBe(false);
  });

  it("remembers choices in memory when storage access is blocked", () => {
    const blocked = () => { throw new Error("blocked"); };
    vi.stubGlobal("localStorage", { getItem: blocked, setItem: blocked });
    setFilesPrefs({ showRecents: false });
    expect(filesPrefs().showRecents).toBe(false);
  });
});
