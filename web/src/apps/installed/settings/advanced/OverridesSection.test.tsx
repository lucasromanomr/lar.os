// @vitest-environment happy-dom
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AppSettingsDto } from "@/api/appJobs";
import { OverridesSection } from "./OverridesSection";

const api = vi.hoisted(() => ({ saveSettings: vi.fn() }));
vi.mock("@/api/appJobs", () => ({ jobsApi: api, canStreamEvents: false }));

const settings: AppSettingsDto = {
  autoUpdate: false, openInWindow: false, restart: "file", memoryMib: null, readOnly: [], network: "default", gpu: "none", imagePolicy: "follow", imageTags: [], binds: [],
  displayName: null, iconUrl: null, ports: [], env: [{ service: "web", name: "TOKEN", value: "s3cret" }], volumes: [], labels: [], services: ["web"], filePorts: [], fileServices: [], notes: null,
};

const save = () => screen.getByRole("button", { name: "Save" }) as HTMLButtonElement;

afterEach(() => vi.clearAllMocks());

describe("OverridesSection", () => {
  it("hides variable values until asked", () => {
    render(<OverridesSection appId="web" kind="env" settings={settings} busy={false} onSaved={() => {}} />);
    const value = screen.getByLabelText("Value") as HTMLInputElement;
    expect(value.type).toBe("password");
    fireEvent.click(screen.getByRole("switch", { name: "Show values" }));
    expect(value.type).toBe("text");
  });

  it("blocks a bad row and saves the whole list once it is fixed", async () => {
    const onSaved = vi.fn();
    const next = { ...settings, env: [...settings.env, { service: "web", name: "MODE", value: "fast" }] };
    api.saveSettings.mockResolvedValue({ settings: next, job: { jobId: 3, appId: "web" } });
    render(<OverridesSection appId="web" kind="env" settings={settings} busy={false} onSaved={onSaved} />);
    expect(save().disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    const names = screen.getAllByLabelText("Name") as HTMLInputElement[];
    fireEvent.change(names[1]!, { target: { value: "1MODE" } });
    expect(screen.getByText("Letters, digits and _, not starting with a digit")).toBeTruthy();
    expect(save().disabled).toBe(true);
    fireEvent.change(names[1]!, { target: { value: "MODE" } });
    fireEvent.change(screen.getAllByLabelText("Value")[1]!, { target: { value: "fast" } });
    fireEvent.click(save());
    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(next));
    expect(api.saveSettings).toHaveBeenCalledWith("web", { env: next.env });
  });

  it("removes a row", () => {
    render(<OverridesSection appId="web" kind="env" settings={settings} busy={false} onSaved={() => {}} />);
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(screen.queryByLabelText("Name")).toBeNull();
    expect(save().disabled).toBe(false);
  });
});

describe("Compose entries", () => {
  const file = { service: "web", imageTag: "latest", restart: null, memory: null, network: "default" as const, env: ["TOKEN", "TZ"], labels: ["lar.id", "title"], binds: [{ index: 0, readOnly: true }] };
  const port = { service: "web", hostPort: 8080, containerPort: 80, protocol: "tcp" as const };
  const initial = { ...settings, fileServices: [file], filePorts: [port], binds: ["/private"] };

  it("adds a single port override without persisting other Compose entries", () => {
    api.saveSettings.mockResolvedValue({ settings: initial, job: null });
    render(<OverridesSection appId="web" kind="ports" settings={initial} busy={false} onSaved={() => {}} />);
    expect(save().disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: /Customize 8080/ }));
    fireEvent.change(screen.getByLabelText("Server port"), { target: { value: "9090" } });
    fireEvent.click(save());
    expect(api.saveSettings).toHaveBeenCalledWith("web", { ports: [{ ...port, hostPort: 9090 }] });
  });

  it("removes an override to restore inheritance and never fills a new variable with a secret", () => {
    render(<OverridesSection appId="web" kind="env" settings={initial} busy={false} onSaved={() => {}} />);
    expect(screen.getByText("Customized")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(screen.getByText("TOKEN")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Customize TOKEN for web" }));
    expect((screen.getByLabelText("Value") as HTMLInputElement).value).toBe("");
  });

  it("shows reserved labels as read-only", () => {
    render(<OverridesSection appId="web" kind="labels" settings={initial} busy={false} onSaved={() => {}} />);
    expect(screen.queryByRole("button", { name: /Customize lar.id/ })).toBeNull();
    expect(screen.getByRole("button", { name: /Customize title/ })).toBeTruthy();
  });

  it("shows bind permissions without exposing host paths", () => {
    render(<OverridesSection appId="web" kind="volumes" settings={initial} busy={false} onSaved={() => {}} />);
    expect(screen.getByText("Folder 1 · Read only")).toBeTruthy();
    expect(screen.queryByText(/private/)).toBeNull();
  });
});
