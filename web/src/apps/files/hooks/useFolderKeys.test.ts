import { describe, expect, it, vi } from "vitest";
import type { KeyboardEvent } from "react";
import type { FileEntry } from "@/api/files";
import { folderKeyHandler } from "./useFolderKeys";
import type { HistoryNav } from "./useHistoryNav";

const a: FileEntry = { name: "a", path: "D/a", kind: "file", sizeBytes: 1, modified: "2026-12-10T00:00:00Z" };
const nav = { go: vi.fn(), goBack: vi.fn(), goForward: vi.fn() } as unknown as HistoryNav;
const key = (k: string, mod = true) => ({ key: k, metaKey: mod, ctrlKey: false, altKey: false, shiftKey: false, preventDefault: vi.fn() }) as unknown as KeyboardEvent;

function setup(selected: FileEntry[], paste?: () => void) {
  const handlers = { onOpen: vi.fn(), onTrash: vi.fn(), onCopy: vi.fn(), onCut: vi.fn(), onDuplicate: vi.fn(), onInfo: vi.fn() };
  return { handlers, press: folderKeyHandler({ path: "D", selected, nav, handlers, paste }) };
}

describe("folder shortcuts", () => {
  it("copies, cuts, duplicates and opens Get Info for the selection", () => {
    const { handlers, press } = setup([a]);
    press(key("c"));
    press(key("X"));
    press(key("d"));
    press(key("i"));
    expect(handlers.onCopy).toHaveBeenCalledWith([a]);
    expect(handlers.onCut).toHaveBeenCalledWith([a]);
    expect(handlers.onDuplicate).toHaveBeenCalledWith([a]);
    expect(handlers.onInfo).toHaveBeenCalledWith(a);
  });

  it("pastes only when something was copied, and ignores letters without ⌘", () => {
    const paste = vi.fn();
    setup([], paste).press(key("v"));
    expect(paste).toHaveBeenCalledOnce();
    const empty = key("v");
    setup([]).press(empty);
    expect(empty.preventDefault).not.toHaveBeenCalled();
    const { handlers, press } = setup([a]);
    press(key("c", false));
    expect(handlers.onCopy).not.toHaveBeenCalled();
  });
});
