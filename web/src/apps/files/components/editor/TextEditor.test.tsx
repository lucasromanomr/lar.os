// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ApiError } from "@/api/client";
import type { FileEntry } from "@/api/files";
import * as fileText from "@/api/fileText";
import { TextEditor } from "./TextEditor";

const entry: FileEntry = { name: "compose.yml", path: "apps/compose.yml", kind: "file", sizeBytes: 20, modified: "2026-12-11T10:00:00Z" };

describe("TextEditor", () => {
  it("opens the text with its language and nothing to save yet", async () => {
    vi.spyOn(fileText, "readWholeText").mockResolvedValue({ text: "services:\n  web: {}", modified: "2026-12-11T10:00:00Z" });
    render(<TextEditor entry={entry} onClose={vi.fn()} onDownload={vi.fn()} />);
    expect(await screen.findByText("YAML")).toBeTruthy();
    // The toolbar appears before CodeMirror and its YAML grammar finish loading.
    const editor = await screen.findByRole("textbox");
    await vi.dynamicImportSettled();
    expect(editor.textContent).toContain("services:");
    expect(screen.getByRole("button", { name: "Save" }).hasAttribute("disabled")).toBe(true);
  });

  it("explains why a file cannot be edited and offers the download", async () => {
    vi.spyOn(fileText, "readWholeText").mockRejectedValue(new ApiError(0, "not_utf8_text", "x"));
    const onDownload = vi.fn();
    render(<TextEditor entry={{ ...entry, name: "blob.txt" }} onClose={vi.fn()} onDownload={onDownload} />);
    expect((await screen.findByRole("alert")).textContent).toContain("isn't plain text");
    screen.getAllByRole("button", { name: "Download" }).at(-1)?.click();
    expect(onDownload).toHaveBeenCalled();
  });
});
