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

  it("asks the server for photo and video thumbnails, with a play badge on videos", () => {
    const photo = render(<FileIcon entry={file("IMG_1.HEIC", 40 * 1024 * 1024)} size={64} thumbnail />);
    expect(photo.container.querySelector("img")?.getAttribute("src")).toBe("/api/v1/files/thumbnail?path=Docs%2FIMG_1.HEIC");
    const video = render(<FileIcon entry={file("trip.mov")} size={64} thumbnail />);
    expect(video.container.querySelector("img")?.getAttribute("src")).toContain("thumbnail?path=Docs%2Ftrip.mov");
    expect(video.container.querySelectorAll("svg")).toHaveLength(1);
  });

  it("loads small SVGs themselves and skips big ones", () => {
    const small = render(<FileIcon entry={file("logo.svg")} size={64} thumbnail />);
    expect(small.container.querySelector("img")?.getAttribute("src")).toContain("/download?path=Docs%2Flogo.svg&inline=1");
    const big = render(<FileIcon entry={file("map.svg", 9 * 1024 * 1024)} size={64} thumbnail />);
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
