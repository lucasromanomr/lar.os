// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { mediaApi } from "@/api/media";
import { filesPrefs } from "../hooks/useFilesPrefs";
import { FilesSettingsPage } from "./FilesSettingsPage";

describe("FilesSettingsPage", () => {
  it("changes and stores the Files prefs for this device", () => {
    render(<FilesSettingsPage />);
    fireEvent.click(screen.getByRole("switch", { name: "Show hidden files" }));
    fireEvent.click(screen.getByRole("radio", { name: "List" }));
    expect(filesPrefs()).toMatchObject({ showHidden: true, view: "list" });
    expect(JSON.parse(localStorage.getItem("lar.files") ?? "{}")).toMatchObject({ showHidden: true, view: "list" });
  });

  it("sets how the video player's arrows, skips and volume work", () => {
    render(<FilesSettingsPage />);
    fireEvent.click(screen.getByRole("radio", { name: "Skip" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Skip by" }), { target: { value: "30" } });
    fireEvent.click(screen.getByRole("switch", { name: "Remember volume" }));
    expect(filesPrefs()).toMatchObject({ arrowKeys: "seek", seekStep: 30, rememberVolume: false });
  });

  it("shows what the server decodes and encodes videos on", async () => {
    vi.spyOn(mediaApi, "acceleration").mockResolvedValue({ decoder: "drm", hardwareDecode: true, encoder: "software", hardwareEncode: false });
    render(<FilesSettingsPage />);
    expect(await screen.findByText("GPU (Raspberry Pi)")).toBeTruthy();
    expect(screen.getByText("processor")).toBeTruthy();
  });
});
