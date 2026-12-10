// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { filesApi, type FileEntry } from "@/api/files";
import { tagsOf } from "../../hooks/useTags";
import { TagsDialog } from "./TagsDialog";

const file = (path: string): FileEntry => ({ name: path, path, kind: "file", sizeBytes: 1, modified: "2026-12-10T00:00:00Z" });

describe("TagsDialog", () => {
  it("tags every item at once and rolls back when the server refuses", async () => {
    const save = vi.spyOn(filesApi, "setTags").mockResolvedValue(undefined);
    const onError = vi.fn();
    render(<TagsDialog entries={[file("a"), file("b")]} onClose={vi.fn()} onError={onError} />);
    fireEvent.click(screen.getByRole("button", { name: "Red" }));
    expect(save).toHaveBeenCalledWith("a", ["red"]);
    expect(save).toHaveBeenCalledWith("b", ["red"]);
    expect(screen.getByRole("button", { name: "Red" }).getAttribute("aria-pressed")).toBe("true");

    save.mockRejectedValueOnce(new Error("no"));
    fireEvent.click(screen.getByRole("button", { name: "Blue" }));
    await waitFor(() => expect(onError).toHaveBeenCalled());
    expect(tagsOf("a")).toEqual(["red"]);
  });
});
