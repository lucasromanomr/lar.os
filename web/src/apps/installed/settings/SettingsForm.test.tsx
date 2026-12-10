// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppSettingsDto } from "@/api/appJobs";
import { SettingsForm } from "./SettingsForm";

const api = vi.hoisted(() => ({ saveSettings: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));

const initial: AppSettingsDto = { autoUpdate: false, restart: "file", memoryMib: null, readOnly: [], network: "default", binds: ["/DATA/Media"] };

const save = () => screen.getByRole("button", { name: "Save" }) as HTMLButtonElement;

afterEach(() => vi.clearAllMocks());

describe("SettingsForm", () => {
  it("saves only what changed and warns about the restart", async () => {
    api.saveSettings.mockResolvedValue({ settings: { ...initial, readOnly: ["/DATA/Media"], network: "shared" }, job: { jobId: 4, appId: "web" } });
    render(<SettingsForm appId="web" initial={initial} busy={false} />);
    expect(save().disabled).toBe(true);
    fireEvent.click(screen.getByRole("switch", { name: "Mount /DATA/Media read only" }));
    fireEvent.click(screen.getByRole("radio", { name: "Shared" }));
    expect(screen.getByText(/Saving restarts the app/)).toBeTruthy();
    fireEvent.click(save());
    expect(api.saveSettings).toHaveBeenCalledWith("web", { readOnly: ["/DATA/Media"], network: "shared" });
    await waitFor(() => expect(save().disabled).toBe(true));
  });

  it("blocks a memory limit that is too small", () => {
    render(<SettingsForm appId="web" initial={initial} busy={false} />);
    fireEvent.change(screen.getByLabelText("Memory limit"), { target: { value: "8" } });
    expect(screen.getByText("At least 32")).toBeTruthy();
    expect(save().disabled).toBe(true);
  });

  it("turns automatic updates on without a restart note", () => {
    api.saveSettings.mockResolvedValue({ settings: { ...initial, autoUpdate: true }, job: null });
    render(<SettingsForm appId="web" initial={initial} busy={false} />);
    fireEvent.click(screen.getByRole("switch", { name: "Update automatically" }));
    expect(screen.queryByText(/Saving restarts the app/)).toBeNull();
    fireEvent.click(save());
    expect(api.saveSettings).toHaveBeenCalledWith("web", { autoUpdate: true });
  });
});
