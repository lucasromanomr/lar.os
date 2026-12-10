// @vitest-environment happy-dom
import { fireEvent, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { FileEntry } from "@/api/files";
import { FileIcon } from "./FileIcon";

const file = (name: string, sizeBytes = 2048): FileEntry => ({ name, path: `Docs/${name}`, kind: "file", sizeBytes, modified: "2026-12-10T12:00:00Z" });

describe("FileIcon thumbnails", () => {
  it("asks the server for a PDF's first page", () => {
    const { container } = render(<FileIcon entry={file("Invoice.PDF")} size={64} thumbnail />);
    expect(container.querySelector("img")?.getAttribute("src")).toBe("/api/v1/files/thumbnail?path=Docs%2FInvoice.PDF");
  });

  it("loads small images themselves and skips big ones", () => {
    const small = render(<FileIcon entry={file("a.png")} size={64} thumbnail />);
    expect(small.container.querySelector("img")?.getAttribute("src")).toContain("/download?path=Docs%2Fa.png&inline=1");
    const big = render(<FileIcon entry={file("b.png", 9 * 1024 * 1024)} size={64} thumbnail />);
    expect(big.container.querySelector("img")).toBeNull();
  });

  it("falls back to the kind glyph when the picture fails", () => {
    const { container } = render(<FileIcon entry={file("broken.pdf")} size={64} thumbnail />);
    fireEvent.error(container.querySelector("img")!);
    expect(container.querySelector("img")).toBeNull();
    expect(container.querySelector("[data-type=document]")).not.toBeNull();
  });

  it("keeps glyphs when thumbnails are off (list view)", () => {
    const { container } = render(<FileIcon entry={file("Invoice.pdf")} size={20} />);
    expect(container.querySelector("img")).toBeNull();
  });
});
