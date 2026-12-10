// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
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
});
