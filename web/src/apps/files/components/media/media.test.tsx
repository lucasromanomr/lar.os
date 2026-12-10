// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { FileEntry } from "@/api/files";
import { MediaViewer } from "./MediaViewer";

const file = (name: string): FileEntry => ({ name, path: `M/${name}`, kind: "file", sizeBytes: 10, modified: "2026-12-10T12:00:00Z" });
const entries = [file("a.mp4"), file("photo.jpg"), file("b.mkv"), file("notes.txt")];

describe("MediaViewer", () => {
  it("plays a video with the folder's other videos and moves on when it ends", () => {
    const onPath = vi.fn();
    render(<MediaViewer entries={entries} path="M/a.mp4" onPath={onPath} onDownload={vi.fn()} />);
    const video = document.querySelector("video");
    expect(video?.getAttribute("src")).toBe("/api/v1/files/download?path=M%2Fa.mp4&inline=1");
    expect(screen.getByRole("navigation").querySelectorAll("li")).toHaveLength(2);
    fireEvent.ended(video!);
    expect(onPath).toHaveBeenCalledWith("M/b.mkv");
  });

  it("offers a download when the browser cannot play the video", () => {
    const onDownload = vi.fn();
    render(<MediaViewer entries={entries} path="M/b.mkv" onPath={vi.fn()} onDownload={onDownload} />);
    fireEvent.error(document.querySelector("video")!);
    expect(screen.getByRole("alert").textContent).toContain("can't play");
  });

  it("shows photos in the image preview and nothing for other files", () => {
    const photo = render(<MediaViewer entries={entries} path="M/photo.jpg" onPath={vi.fn()} onDownload={vi.fn()} />);
    expect(document.querySelector("img[alt='photo.jpg']")).not.toBeNull();
    photo.unmount();
    const { container } = render(<MediaViewer entries={entries} path="M/notes.txt" onPath={vi.fn()} onDownload={vi.fn()} />);
    expect(container.innerHTML).toBe("");
  });
});
