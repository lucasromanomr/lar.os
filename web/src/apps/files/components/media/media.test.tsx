// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { FileEntry } from "@/api/files";
import { mediaApi } from "@/api/media";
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

  it("switches to the server's conversion, then offers a download if that fails too", async () => {
    const acceleration = { decoder: "vaapi", hardwareDecode: true, encoder: "software", hardwareEncode: false };
    const info = { durationSeconds: 120, acceleration };
    vi.spyOn(mediaApi, "videoInfo").mockResolvedValue(info);
    render(<MediaViewer entries={entries} path="M/b.mkv" onPath={vi.fn()} onDownload={vi.fn()} />);
    fireEvent.error(document.querySelector("video")!);
    expect(document.querySelector("video")?.getAttribute("src")).toBe("/api/v1/media/video/stream?path=M%2Fb.mkv&start=0");
    expect((await screen.findByText(/GPU \(VA-API\)/)).textContent).toContain("encodes on processor");
    fireEvent.change(screen.getByRole("slider"), { target: { value: "60" } });
    expect(document.querySelector("video")?.getAttribute("src")).toContain("start=60");
    fireEvent.error(document.querySelector("video")!);
    expect(screen.getByRole("alert").textContent).toContain("can't be played");
  });

  it("shows photos in the image preview and nothing for other files", () => {
    const photo = render(<MediaViewer entries={entries} path="M/photo.jpg" onPath={vi.fn()} onDownload={vi.fn()} />);
    expect(document.querySelector("img[alt='photo.jpg']")).not.toBeNull();
    photo.unmount();
    const { container } = render(<MediaViewer entries={entries} path="M/notes.txt" onPath={vi.fn()} onDownload={vi.fn()} />);
    expect(container.innerHTML).toBe("");
  });
});
