// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { filesApi, type FileEntry } from "@/api/files";
import { OpenWithSheet } from "./OpenWithSheet";

const scan: FileEntry = { name: "scan", path: "Docs/scan", kind: "file", sizeBytes: 2048, modifiedAt: "2026-12-10T00:00:00Z" } as FileEntry;

function renderSheet() {
  const actions = { onView: vi.fn(), onDownload: vi.fn(), onShare: vi.fn(), onInfo: vi.fn(), onClose: vi.fn() };
  render(<OpenWithSheet entry={scan} {...actions} />);
  return actions;
}

describe("OpenWithSheet", () => {
  it("says what the file really is and offers the matching viewer", async () => {
    vi.spyOn(filesApi, "identify").mockResolvedValueOnce({ kind: "image", mime: "image/png", extension: "png" });
    const actions = renderSheet();
    expect(await screen.findByText("Picture: looks like a .png file")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Open as Picture/ }));
    expect(actions.onView).toHaveBeenCalledWith("image");
  });

  it("falls back to download when the content is unknown", async () => {
    vi.spyOn(filesApi, "identify").mockRejectedValueOnce(new Error("boom"));
    const actions = renderSheet();
    expect(await screen.findByText("Couldn't tell what this file holds.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Download/ }));
    expect(actions.onDownload).toHaveBeenCalled();
  });
});
