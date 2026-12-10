// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { shareLinksApi } from "@/api/shareLinks";
import type { FileEntry } from "@/api/files";
import { ShareDialog } from "./ShareDialog";

const entry = { name: "a.txt", path: "a.txt", kind: "file", sizeBytes: 1, modified: "2026-12-10T00:00:00Z" } as FileEntry;

describe("ShareDialog", () => {
  it("cannot be dismissed while the link is being created", () => {
    vi.spyOn(shareLinksApi, "create").mockReturnValue(new Promise(() => {}));
    const onClose = vi.fn();
    render(<ShareDialog entry={entry} onClose={onClose} />);
    fireEvent.click(screen.getByRole("button", { name: "Create Link" }));
    const cancel = screen.getByRole("button", { name: "Cancel" });
    expect(cancel.hasAttribute("disabled")).toBe(true);
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(onClose).not.toHaveBeenCalled();
  });
});
