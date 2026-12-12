// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { filesApi } from "@/api/files";
import { setCurrentUser } from "@/auth/currentUser";
import { mediaApi } from "@/api/media";
import { recordOpened } from "../hooks/useRecents";
import { filesPrefs } from "../hooks/useFilesPrefs";
import { FilesSettingsPage } from "./FilesSettingsPage";

describe("FilesSettingsPage", () => {
  beforeEach(() => {
    setCurrentUser({ username: "owner", role: "admin" });
    vi.spyOn(filesApi, "index").mockRejectedValue(new Error("unavailable"));
    vi.spyOn(mediaApi, "acceleration").mockResolvedValue({ decoder: "drm", hardwareDecode: true, encoder: "software", hardwareEncode: false });
  });
  afterEach(() => {
    setCurrentUser(null);
    vi.restoreAllMocks();
  });

  it("changes and stores the Files prefs for this device", () => {
    render(<FilesSettingsPage />);
    fireEvent.click(screen.getByRole("switch", { name: "Show hidden files" }));
    fireEvent.click(screen.getByRole("radio", { name: "List" }));
    expect(filesPrefs()).toMatchObject({ showHidden: true, view: "list" });
    expect(JSON.parse(localStorage.getItem("lar.files:owner") ?? "{}")).toMatchObject({ showHidden: true, view: "list" });
  });

  it("chooses a default direction and clears history even while Recents is hidden", () => {
    recordOpened({ kind: "file", path: "a" });
    render(<FilesSettingsPage />);
    fireEvent.change(screen.getByRole("combobox", { name: "Direction" }), { target: { value: "descending" } });
    fireEvent.click(screen.getByRole("switch", { name: "Show Recents" }));
    expect(filesPrefs()).toMatchObject({ sort: { ascending: false }, showRecents: false });
    const clear = screen.getByRole("button", { name: "Clear Recents" });
    expect(clear.hasAttribute("disabled")).toBe(false);
    fireEvent.click(clear);
    expect(clear.hasAttribute("disabled")).toBe(true);
  });

  it("sets how the video player's arrows, skips and volume work", () => {
    render(<FilesSettingsPage />);
    fireEvent.click(screen.getByRole("radio", { name: "Skip" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Skip by" }), { target: { value: "30" } });
    fireEvent.click(screen.getByRole("switch", { name: "Remember volume" }));
    expect(filesPrefs()).toMatchObject({ arrowKeys: "seek", seekStep: 30, rememberVolume: false });
  });

  it("shows what the server decodes and encodes videos on", async () => {
    render(<FilesSettingsPage />);
    expect(await screen.findByText("GPU (Raspberry Pi)")).toBeTruthy();
    expect(screen.getByText("processor")).toBeTruthy();
  });
});
