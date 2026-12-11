// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppSettingsDto } from "@/api/appJobs";
import { SettingsForm } from "./SettingsForm";

const api = vi.hoisted(() => ({ saveSettings: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api }));

const initial: AppSettingsDto = { autoUpdate: false, openInWindow: false, restart: "file", memoryMib: null, readOnly: [], network: "default", gpu: "none", imagePolicy: "follow", binds: ["/DATA/Media"],
  displayName: null, iconUrl: null, ports: [], env: [], volumes: [], labels: [], services: ["web"], filePorts: [], notes: null };

const save = () => screen.getByRole("button", { name: "Save" }) as HTMLButtonElement;

afterEach(() => vi.clearAllMocks());

describe("SettingsForm", () => {
  it("saves only what changed and warns about the restart", async () => {
    api.saveSettings.mockResolvedValue({ settings: { ...initial, readOnly: ["/DATA/Media"], network: "shared" }, job: { jobId: 4, appId: "web" } });
    render(<SettingsForm appId="web" initial={initial} gpu={null} busy={false} />);
    expect(save().disabled).toBe(true);
    fireEvent.click(screen.getByRole("switch", { name: "Mount /DATA/Media read only" }));
    fireEvent.click(screen.getByRole("radio", { name: "Shared" }));
    expect(screen.getByText(/Saving restarts the app/)).toBeTruthy();
    fireEvent.click(save());
    expect(api.saveSettings).toHaveBeenCalledWith("web", { readOnly: ["/DATA/Media"], network: "shared" });
    await waitFor(() => expect(save().disabled).toBe(true));
  });

  it("blocks a memory limit that is too small", () => {
    render(<SettingsForm appId="web" initial={initial} gpu={null} busy={false} />);
    fireEvent.change(screen.getByLabelText("Memory limit"), { target: { value: "8" } });
    expect(screen.getByText("At least 32")).toBeTruthy();
    expect(save().disabled).toBe(true);
  });

  it("turns automatic updates on without a restart note", () => {
    api.saveSettings.mockResolvedValue({ settings: { ...initial, autoUpdate: true }, job: null });
    render(<SettingsForm appId="web" initial={initial} gpu={null} busy={false} />);
    fireEvent.click(screen.getByRole("switch", { name: "Update automatically" }));
    expect(screen.queryByText(/Saving restarts the app/)).toBeNull();
    fireEvent.click(save());
    expect(api.saveSettings).toHaveBeenCalledWith("web", { autoUpdate: true });
  });
});

describe("SettingsForm GPU", () => {
  const gpu = { renderNodes: ["/dev/dri/renderD128"], videoDevices: [], groups: [993], nvidia: false, available: true };

  it("offers the GPU the server has", () => {
    api.saveSettings.mockResolvedValue({ settings: { ...initial, gpu: "auto" }, job: { jobId: 5, appId: "web" } });
    render(<SettingsForm appId="web" initial={initial} gpu={gpu} busy={false} />);
    expect(screen.getByText("Gives the app renderD128")).toBeTruthy();
    fireEvent.click(screen.getByRole("switch", { name: "Use the GPU" }));
    fireEvent.click(save());
    expect(api.saveSettings).toHaveBeenCalledWith("web", { gpu: "auto" });
  });

  it("cannot turn the GPU on when there is none", () => {
    render(<SettingsForm appId="web" initial={initial} gpu={{ ...gpu, renderNodes: [], available: false }} busy={false} />);
    expect((screen.getByRole("switch", { name: "Use the GPU" }) as HTMLInputElement).disabled).toBe(true);
  });
});

describe("SettingsForm image updates", () => {
  it("pins the running build, explaining what it means", () => {
    api.saveSettings.mockResolvedValue({ settings: { ...initial, imagePolicy: "pinned" }, job: { jobId: 6, appId: "web" } });
    render(<SettingsForm appId="web" initial={initial} gpu={null} busy={false} />);
    expect(screen.getByText(/Moving tags such as latest/)).toBeTruthy();
    fireEvent.click(screen.getByRole("radio", { name: "Pin this build" }));
    expect(screen.getByText(/keeps running the exact build/)).toBeTruthy();
    fireEvent.click(save());
    expect(api.saveSettings).toHaveBeenCalledWith("web", { imagePolicy: "pinned" });
  });
});
